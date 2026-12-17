defmodule BeepWeb.ApkControllerTest do
  # Not async: it changes the app's config.
  use BeepWeb.ConnCase, async: false

  require Ecto.Query

  setup :register_and_log_in_user

  # A stand-in for a beep checkout with the phone app built in it.
  setup do
    dir = Path.join(System.tmp_dir!(), "beep-checkout-#{System.unique_integer([:positive])}")
    folder = Path.join(dir, "android/app/build/outputs/apk/debug")
    File.mkdir_p!(folder)
    old = Application.get_env(:beep, Beep.Apps)
    Application.put_env(:beep, Beep.Apps, Keyword.put(old || [], :checkout, dir))

    on_exit(fn ->
      if old,
        do: Application.put_env(:beep, Beep.Apps, old),
        else: Application.delete_env(:beep, Beep.Apps)

      File.rm_rf!(dir)
    end)

    {:ok, folder: folder}
  end

  test "the first account downloads the checkout's build, named by its version", ctx do
    assert ctx.conn |> get(~p"/downloads/beep.apk") |> text_response(404) == "Not found"

    File.write!(Path.join(ctx.folder, "app-debug.apk"), "PK\x03\x04 not an APK")

    File.write!(
      Path.join(ctx.folder, "output-metadata.json"),
      ~s({"elements": [{"versionCode": 503130, "versionName": "0.1.185"}]})
    )

    conn = get(ctx.conn, ~p"/downloads/beep.apk")
    assert response(conn, 200) == "PK\x03\x04 not an APK"

    assert get_resp_header(conn, "content-disposition") ==
             [~s(attachment; filename="beep-0.1.185.apk")]
  end

  test "not for a later account, or from outside this network", ctx do
    File.write!(Path.join(ctx.folder, "app-debug.apk"), "PK\x03\x04 not an APK")

    outside = %{ctx.conn | remote_ip: {203, 0, 113, 9}}
    assert outside |> get(~p"/downloads/beep.apk") |> text_response(404) == "Not found"

    # Made in the same second: the first account is the one made earlier.
    other = Beep.AccountsFixtures.user_fixture()

    Beep.Repo.update_all(
      Ecto.Query.from(u in Beep.Accounts.User, where: u.id == ^other.id),
      set: [inserted_at: DateTime.add(DateTime.utc_now(:second), -3600)]
    )

    assert ctx.conn |> get(~p"/downloads/beep.apk") |> text_response(404) == "Not found"
  end

  test "the old Apps page sends you to Phones, where it is now", ctx do
    assert ctx.conn |> get("/apps") |> redirected_to() == "/devices"
  end
end
