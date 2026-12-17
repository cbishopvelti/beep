defmodule BeepWeb.DeviceApkTest do
  # Not async: it changes the app's config (the checkout the build is read from).
  use BeepWeb.ConnCase, async: false

  import Beep.AccountsFixtures

  alias Beep.Devices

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

    user = user_fixture()
    {code, _} = Devices.start_code(user)
    {:ok, %{device: device, key: key}} = Devices.sign_in_with_code(code, "Pixel")
    {:ok, debug: Path.join(dir, "android/app/build/outputs/apk/debug"), id: device.id, key: key}
  end

  test "a signed-in phone downloads the build the token describes", %{debug: debug} = c do
    none =
      build_conn()
      |> post(~p"/api/devices/apk", device_id: c.id, device_key: c.key)
      |> json_response(404)

    assert none["error"] =~ "no build"

    File.write!(Path.join(debug, "app-debug.apk"), "PK\x03\x04 the app")

    File.write!(
      Path.join(debug, "output-metadata.json"),
      ~s({"elements": [{"versionCode": 503130, "versionName": "0.1.185"}]})
    )

    t =
      build_conn()
      |> post(~p"/api/devices/token", device_id: c.id, device_key: c.key)
      |> json_response(200)

    assert t["app"]["version"] == "0.1.185"

    conn = build_conn() |> post(~p"/api/devices/apk", device_id: c.id, device_key: c.key)
    assert conn.status == 200
    assert conn.resp_body == "PK\x03\x04 the app"
    assert [type] = get_resp_header(conn, "content-type")
    assert type =~ "application/vnd.android.package-archive"
  end

  test "only for a phone that's signed in", c do
    File.write!(Path.join(c.debug, "app-debug.apk"), "PK\x03\x04 the app")

    for params <- [%{device_id: c.id, device_key: "bm9wZQ"}, %{}] do
      assert build_conn() |> post(~p"/api/devices/apk", params) |> json_response(401)
    end
  end
end
