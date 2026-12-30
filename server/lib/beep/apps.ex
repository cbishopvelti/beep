defmodule Beep.Apps do
  @moduledoc """
  The phone app the Phones page (`BeepWeb.PhoneApps`) offers, and its settings.

  The page has one build of the phone app: the one made from the beep checkout this server runs
  from (`:checkout`, `BEEP_REPO`; in dev, this checkout). `bin/ensure-android-apk` builds it,
  which clawswap runs on `up` and after every switch and pull, so it follows the branch the
  checkout is on. `android_build/0` reads what that left in `android/app/build/`:

    - `outputs/apk/debug/app-debug.apk`, the APK, and Gradle's `output-metadata.json` beside it
      (its `versionCode` and `versionName`, as `0.1.185`);
    - `beep-apk-source`, the branch and commit it was built from and the watch app it carries;
    - `beep-apk-status`, a line saying how the last run went (`android_build_status/0`).

  The page installs it on phones with adb (`Beep.Apps.Adb`). That runs commands on this machine,
  so it's only for the server's first account (`Beep.Accounts.first_user?/1`), and only when
  `:adb` isn't turned off (`config :beep, Beep.Apps, adb: false`, or `BEEP_ADB=0`).
  """

  @package "com.cbishopvelti.beep"

  @doc "The phone app's Android package."
  def android_package, do: @package

  @doc """
  Whether this server runs adb for the Phones page: on in dev, off in production unless
  `BEEP_ADB=1`.
  """
  def adb_install?, do: config(:adb) != false

  @doc false
  def adb_path, do: config(:adb_path)

  @doc "The beep checkout whose build of the phone app this server offers, or nil without one."
  def checkout do
    case config(:checkout) do
      dir when is_binary(dir) and dir != "" -> dir
      _ -> nil
    end
  end

  @doc """
  The phone app built from the checkout, or nil when there's no APK there:

      %{path: ".../app-debug.apk", code: 503130, name: "0.1.185", built: ~U[...], size: 41234567,
        branch: "feat/x", commit: "1a2b3c4d...", subject: "Results sync", dirty: false,
        watch: "0.0.21", code_id: "9c1f0a2b3c4d.5e6f708192a3"}

  `code` is its `versionCode`, the minute it was built (`built_at/1`), which is what Android
  compares: a phone takes a higher one over a lower one, and refuses to go back without
  uninstalling, which would delete its results (`Beep.Apps.Adb.install/2` never does). `name` is
  the version people see. `built` is from `code`, else the file's time. `branch` is nil for a
  detached HEAD, and all of `branch`, `commit`, `subject` and `watch` when the APK wasn't built by
  `bin/ensure-android-apk` (Gradle by hand), which leaves nothing saying. `code_id` is the
  fingerprint of the code it was built from (`android/tools/code-id`), out of the APK itself, so
  it's right however it was built; nil for an APK from before there was one.
  """
  def android_build do
    with dir when is_binary(dir) <- checkout(),
         folder = Path.join(dir, "android/app/build/outputs/apk/debug"),
         path = Path.join(folder, "app-debug.apk"),
         {:ok, %{type: :regular, size: size, mtime: mtime}} <- File.stat(path, time: :posix) do
      meta = output_metadata(folder)
      code = if is_integer(meta["versionCode"]), do: meta["versionCode"]
      source = build_source(dir)

      %{
        path: path,
        code: code,
        name: if(is_binary(meta["versionName"]), do: meta["versionName"]),
        built: built_at(code) || DateTime.from_unix!(mtime),
        size: size,
        branch: source["branch"],
        commit: source["commit"],
        subject: source["subject"],
        dirty: source["dirty"] == "1",
        watch: source["watch"],
        code_id: code_id(path)
      }
    else
      _ -> nil
    end
  end

  @doc """
  The checkout's build as phones hear of it, with each sync token
  (`BeepWeb.DeviceApiController.token/2`): its version, when it was built (Unix seconds) and the
  watch app it carries, so a phone can say whether the server has a newer one, and the fingerprint
  of its code (`code`, `android_build/0`'s `code_id`), so it can say whether it's the same as its
  own, which the same version doesn't. Nil without a build.

      %{version: "0.1.185", built: 1797413400, watch: "0.0.21", code: "9c1f0a2b3c4d.5e6f708192a3"}
  """
  def for_phones do
    case android_build() do
      %{name: name, built: built, watch: watch, code_id: code} ->
        %{version: name, built: DateTime.to_unix(built), watch: watch, code: code}

      nil ->
        nil
    end
  end

  @doc """
  How `bin/ensure-android-apk`'s last run went, when that's worth saying: why it didn't build
  ("Not built: there's no Android SDK ..."), or that the build failed. Nil when it built, or
  hasn't run.
  """
  def android_build_status do
    with dir when is_binary(dir) <- checkout(),
         {:ok, text} <- File.read(Path.join(dir, "android/app/build/beep-apk-status")),
         line when line not in ["", "Built."] <- text |> String.trim() |> String.slice(0, 300) do
      line
    else
      _ -> nil
    end
  end

  @doc """
  Where the checkout is now: `%{branch: "main" | nil, commit: "1a2b3c4d..."}`, or nil when git
  can't say. The page compares it with what the APK was built from.
  """
  def checkout_head do
    with dir when is_binary(dir) <- checkout(),
         git when is_binary(git) <- System.find_executable("git"),
         {commit, 0} <- System.cmd(git, ["-C", dir, "rev-parse", "HEAD"], stderr_to_stdout: true) do
      branch =
        case System.cmd(git, ["-C", dir, "symbolic-ref", "--short", "-q", "HEAD"],
               stderr_to_stdout: true
             ) do
          {name, 0} -> blank_nil(name)
          _ -> nil
        end

      %{branch: branch, commit: String.trim(commit)}
    else
      _ -> nil
    end
  rescue
    _ -> nil
  end

  @doc """
  When a build with this `versionCode` was made: the phone app's code is the minute it was built,
  counted from the start of 2026 (`android/app/build.gradle.kts`, `buildMinute`).
  """
  def built_at(code) when is_integer(code) and code > 0,
    do: DateTime.from_unix!(1_767_225_600 + code * 60)

  def built_at(_), do: nil

  @doc false
  def config(key), do: Application.get_env(:beep, __MODULE__, [])[key]

  # What Gradle says of the APK it made: `%{"versionCode" => ..., "versionName" => ...}`.
  defp output_metadata(folder) do
    with {:ok, json} <- File.read(Path.join(folder, "output-metadata.json")),
         {:ok, %{"elements" => [%{} = element | _]}} <- Jason.decode(json) do
      element
    else
      _ -> %{}
    end
  end

  # The APK's assets/beep-code (android/app/build.gradle.kts). An APK is a zip, and this reads only
  # its list of files and that one.
  defp code_id(path) do
    file = ~c"assets/beep-code"

    case :zip.unzip(String.to_charlist(path), [:memory, file_list: [file]]) do
      {:ok, [{_, id}]} -> blank_nil(id)
      _ -> nil
    end
  end

  # bin/ensure-android-apk's beep-apk-source: `key=value` lines.
  defp build_source(dir) do
    case File.read(Path.join(dir, "android/app/build/beep-apk-source")) do
      {:ok, text} ->
        for line <- String.split(text, "\n", trim: true),
            [key, value] <- [String.split(line, "=", parts: 2)],
            value = blank_nil(value),
            into: %{},
            do: {key, value}

      _ ->
        %{}
    end
  end

  defp blank_nil(s) do
    case String.trim(s) do
      "" -> nil
      s -> s
    end
  end
end
