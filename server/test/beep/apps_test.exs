defmodule Beep.AppsTest do
  # Not async: it changes the app's config.
  use ExUnit.Case, async: false

  alias Beep.Apps

  # A stand-in for a beep checkout, as bin/ensure-android-apk leaves android/app/build.
  setup do
    dir = Path.join(System.tmp_dir!(), "beep-checkout-#{System.unique_integer([:positive])}")
    File.mkdir_p!(Path.join(dir, "android/app/build/outputs/apk/debug"))
    old = Application.get_env(:beep, Beep.Apps)
    Application.put_env(:beep, Beep.Apps, Keyword.put(old || [], :checkout, dir))

    on_exit(fn ->
      if old,
        do: Application.put_env(:beep, Beep.Apps, old),
        else: Application.delete_env(:beep, Beep.Apps)

      File.rm_rf!(dir)
    end)

    {:ok, dir: dir, build: Path.join(dir, "android/app/build")}
  end

  defp apk(build, metadata \\ nil) do
    File.write!(Path.join(build, "outputs/apk/debug/app-debug.apk"), "PK\x03\x04 not an APK")

    if metadata,
      do: File.write!(Path.join(build, "outputs/apk/debug/output-metadata.json"), metadata)
  end

  test "a build's versionCode is the minute it was built, from the start of 2026" do
    assert Apps.built_at(0) == nil
    assert Apps.built_at(nil) == nil
    assert Apps.built_at(1) == ~U[2026-01-01 00:01:00Z]
    # 16 Dec 2026, 09:30 UTC.
    assert Apps.built_at(503_130) == ~U[2026-12-16 09:30:00Z]
  end

  test "there's no build without an APK in the checkout, or without a checkout", %{build: build} do
    assert Apps.android_build() == nil
    assert Apps.android_build_status() == nil
    assert Apps.for_phones() == nil

    apk(build)
    assert %{} = Apps.android_build()

    Application.put_env(:beep, Beep.Apps, [])
    assert Apps.checkout() == nil
    assert Apps.android_build() == nil
    assert Apps.android_build_status() == nil
    assert Apps.checkout_head() == nil
  end

  test "the checkout's build, with its version and what it was built from", %{build: build} do
    apk(build, ~s({"elements": [{"versionCode": 503130, "versionName": "0.1.185"}]}))

    File.write!(Path.join(build, "beep-apk-source"), """
    branch=feat/checkout-apk
    commit=1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d
    subject=a = b: the Apps page
    dirty=1
    watch=0.0.21
    """)

    assert %{
             code: 503_130,
             name: "0.1.185",
             built: ~U[2026-12-16 09:30:00Z],
             size: 15,
             branch: "feat/checkout-apk",
             commit: "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d",
             subject: "a = b: the Apps page",
             dirty: true,
             watch: "0.0.21"
           } = build = Apps.android_build()

    assert File.regular?(build.path)

    # What phones hear of it with each sync token.
    assert Apps.for_phones() == %{
             version: "0.1.185",
             built: DateTime.to_unix(~U[2026-12-16 09:30:00Z]),
             watch: "0.0.21",
             code: nil
           }

    assert BeepWeb.PhoneApps.source(build) ==
             "feat/checkout-apk @ 1a2b3c4, with changes not committed: a = b: the Apps page"
  end

  test "an APK Gradle built by hand has a version but nothing saying what from", %{build: build} do
    apk(build, ~s({"elements": [{"versionCode": 503130, "versionName": "0.1.185"}]}))

    assert %{name: "0.1.185", branch: nil, commit: nil, dirty: false, watch: nil} =
             build = Apps.android_build()

    assert BeepWeb.PhoneApps.source(build) == nil

    # A detached HEAD has a commit and no branch.
    File.write!(Path.join(build_dir(), "beep-apk-source"), "branch=\ncommit=1a2b3c4d5e\n")
    assert %{branch: nil, commit: "1a2b3c4d5e", subject: nil} = build = Apps.android_build()
    assert BeepWeb.PhoneApps.source(build) == "a detached HEAD @ 1a2b3c4"
  end

  test "the fingerprint of a build's code comes from the APK itself", %{build: build} do
    code = "9c1f0a2b3c4d.5e6f708192a3"
    path = Path.join(build, "outputs/apk/debug/app-debug.apk")

    zip = fn files ->
      {:ok, {_, apk}} = :zip.create(~c"app.apk", files, [:memory])
      File.write!(path, apk)
    end

    zip.([{~c"AndroidManifest.xml", "x"}, {~c"assets/beep-code", code}])
    assert %{code_id: ^code} = Apps.android_build()
    assert %{code: ^code} = Apps.for_phones()

    # Built where git couldn't say, from before builds had one, and not finished being written.
    zip.([{~c"assets/beep-code", ""}])
    assert %{code: nil} = Apps.for_phones()
    zip.([{~c"AndroidManifest.xml", "x"}])
    assert %{code: nil} = Apps.for_phones()
    apk(build)
    assert %{code: nil} = Apps.for_phones()
  end

  test "an APK with nothing beside it is still a build, dated by its file", %{build: build} do
    apk(build)
    assert %{code: nil, name: nil, built: %DateTime{}} = Apps.android_build()
  end

  test "how the last run went is said only when it didn't build", %{build: build} do
    status = Path.join(build, "beep-apk-status")

    File.write!(status, "Built.\n")
    assert Apps.android_build_status() == nil

    File.write!(
      status,
      "Not built: there's no Android SDK (bin/ensure-android-apk, 16 Dec 09:30).\n"
    )

    assert Apps.android_build_status() =~ "Not built: there's no Android SDK"
  end

  test "the page says when the checkout has moved on from what was built" do
    build = %{commit: "1a2b3c4d5e6f"}

    assert BeepWeb.PhoneApps.moved(build, %{branch: "main", commit: "1a2b3c4d5e6f"}) == nil
    assert BeepWeb.PhoneApps.moved(build, nil) == nil
    assert BeepWeb.PhoneApps.moved(%{commit: nil}, %{branch: "main", commit: "9f8e7d6c5b"}) == nil

    assert BeepWeb.PhoneApps.moved(build, %{branch: "main", commit: "9f8e7d6c5b4a"}) =~
             "The checkout has moved on since, to main @ 9f8e7d6."
  end

  test "where the checkout is, from git", %{dir: dir} do
    assert Apps.checkout_head() == nil

    git = fn args -> {_, 0} = System.cmd("git", ["-C", dir | args], stderr_to_stdout: true) end
    git.(["init", "-q", "-b", "main"])

    git.([
      "-c",
      "user.name=t",
      "-c",
      "user.email=t@example.com",
      "commit",
      "-q",
      "--allow-empty",
      "-m",
      "one"
    ])

    assert %{branch: "main", commit: <<_::binary-size(40)>>} = Apps.checkout_head()
  end

  defp build_dir, do: Path.join(Apps.checkout(), "android/app/build")
end
