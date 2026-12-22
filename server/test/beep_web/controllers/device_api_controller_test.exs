defmodule BeepWeb.DeviceApiControllerTest do
  use BeepWeb.ConnCase, async: true

  import Beep.AccountsFixtures

  alias Beep.Devices

  test "a code signs in, the key gets a token and the hub's address, and sign-out ends it",
       %{conn: conn} do
    user = user_fixture()
    {code, _} = Devices.start_code(user)

    body = conn |> post(~p"/api/devices/code", code: code, name: "Pixel") |> json_response(200)
    assert body["email"] == user.email
    assert body["user_id"] == user.id
    creds = %{device_id: body["device_id"], device_key: body["device_key"]}

    t = build_conn() |> post(~p"/api/devices/token", creds) |> json_response(200)
    assert t["user_id"] == user.id
    assert t["ws_url"] == "ws://www.example.com/v1/ws"
    assert t["expires_at"] > System.system_time(:second)
    # The build this server offers, when it has one (Beep.Apps.for_phones/0).
    assert Map.has_key?(t, "app")

    assert build_conn() |> post(~p"/api/devices/sign-out", creds) |> json_response(200)
    refused = build_conn() |> post(~p"/api/devices/token", creds) |> json_response(401)
    # The phone hears how its sign-in ended, and when, to say so.
    assert refused["how"] == "signed_out"
    assert_in_delta refused["at"], System.system_time(:second), 5
  end

  test "a phone unlinked on the website hears so with its key, nobody else does" do
    user = user_fixture()
    {code, _} = Devices.start_code(user)
    {:ok, %{device: device, key: key}} = Devices.sign_in_with_code(code, "Pixel")
    :ok = Devices.unlink(user, device.id)

    refused =
      build_conn()
      |> post(~p"/api/devices/token", device_id: device.id, device_key: key)
      |> json_response(401)

    assert refused["how"] == "unlinked"
    assert refused["error"] =~ "Phones page"

    wrong =
      build_conn()
      |> post(~p"/api/devices/token", device_id: device.id, device_key: "bm9wZQ")
      |> json_response(401)

    assert wrong == %{"error" => "This phone was signed out."}
  end

  test "a wrong code or password is a 401", %{conn: conn} do
    user = user_fixture() |> set_password()
    assert conn |> post(~p"/api/devices/code", code: "AAAA-AAAA") |> json_response(401)

    assert build_conn()
           |> post(~p"/api/devices/password", email: user.email, password: "nope")
           |> json_response(401)

    assert %{"device_key" => _} =
             build_conn()
             |> post(~p"/api/devices/password",
               email: user.email,
               password: valid_user_password()
             )
             |> json_response(200)
  end
end
