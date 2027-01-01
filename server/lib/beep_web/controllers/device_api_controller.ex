defmodule BeepWeb.DeviceApiController do
  @moduledoc """
  The phone's JSON API (`Beep.Devices`). Every way of signing in answers a device:
  `{"device_id", "device_key", "email"}`, which the phone keeps and trades for sync tokens at
  `/api/devices/token`. Failures are 401 with `{"error": "..."}`. A token refused because the
  phone's sign-in ended also says how and when (`"how"`: `"unlinked"` or `"signed_out"`, `"at"`:
  Unix seconds), which the phone shows (`Beep.Devices.signed_out/2`).

  Signing in (code or password) and asking for a token can also carry the
  app the phone signed in from: `"app"` (its Android package) and `"app_version"`, which the
  Phones page shows (`Beep.Devices.app_name/1`).

  Asking for a token can carry `"max_heart_rate"` too, the one in the phone's Settings (bpm), for
  the Heart rate page's zones.

  A token comes with the phone app build this server offers (`"app"`: its `"version"`, `"built"`
  in Unix seconds, the `"watch"` app it carries and the fingerprint of its `"code"`, or null;
  `Beep.Apps.for_phones/0`), which the phone's Status page compares with its own.
  """

  use BeepWeb, :controller

  alias Beep.Devices

  def code(conn, %{"code" => code} = params),
    do: signed_in(conn, Devices.sign_in_with_code(code, params["name"], params))

  def password(conn, %{"email" => email, "password" => password} = params),
    do: signed_in(conn, Devices.sign_in_with_password(email, password, params["name"], params))

  def token(conn, %{"device_id" => id, "device_key" => key} = params) do
    case Devices.token(id, key, params) do
      {:ok, t} ->
        json(conn, %{
          token: t.token,
          expires_at: t.expires_at,
          user_id: t.user_id,
          ws_url: ws_url(conn),
          app: Beep.Apps.for_phones()
        })

      {:error, _} ->
        case Devices.signed_out(id, key) do
          nil ->
            unauthorized(conn, "This phone was signed out.")

          %{how: how, at: at} ->
            conn
            |> put_status(401)
            |> json(%{error: signed_out_message(how), how: how, at: DateTime.to_unix(at)})
        end
    end
  end

  defp signed_out_message("unlinked"), do: "This phone was unlinked on the website's Phones page."
  defp signed_out_message(_), do: "This phone was signed out from the app."

  def sign_out(conn, %{"device_id" => id, "device_key" => key}) do
    _ = Devices.sign_out(id, key)
    json(conn, %{ok: true})
  end

  @doc """
  The phone app build this server offers (`Beep.Apps.android_build/0`, what the token's `"app"`
  describes), for a signed-in phone to install: its Status page's Update button. 401 for a wrong
  key, 404 with `{"error"}` when there's no build.
  """
  def apk(conn, %{"device_id" => id, "device_key" => key}) do
    cond do
      is_nil(Devices.authenticate(id, key)) ->
        unauthorized(conn, "This phone was signed out.")

      build = Beep.Apps.android_build() ->
        name = if build.name, do: "beep-#{build.name}.apk", else: "beep.apk"

        conn
        |> put_resp_content_type("application/vnd.android.package-archive")
        |> put_resp_header("content-disposition", ~s(attachment; filename="#{name}"))
        |> send_file(200, build.path)

      true ->
        conn |> put_status(404) |> json(%{error: "This server has no build of the app."})
    end
  end

  def apk(conn, _params), do: unauthorized(conn, "This phone was signed out.")

  defp signed_in(conn, {:ok, %{device: device, key: key}}) do
    user = Beep.Accounts.get_user!(device.user_id)
    json(conn, %{device_id: device.id, device_key: key, user_id: user.id, email: user.email})
  end

  defp signed_in(conn, {:error, _}), do: unauthorized(conn, "That didn't work. Try again.")

  defp unauthorized(conn, message),
    do: conn |> put_status(401) |> json(%{error: message})

  @doc """
  The server's address as the request reached it, which a phone can reach again. A page opened
  as localhost gives this machine's local network address instead (`config :beep, :lan_links`),
  so the Phones page can say what to type on a phone on the same Wi-Fi.
  """
  def base_url(conn) do
    # Behind a proxy, the proxy's own address.
    if get_req_header(conn, "x-forwarded-host") != [],
      do: BeepWeb.LinkBase.request_base(conn),
      else: address(conn, public_host(conn.host))
  end

  defp address(conn, host) do
    default_port = if conn.scheme == :https, do: 443, else: 80
    port = if conn.port == default_port, do: "", else: ":#{conn.port}"
    "#{conn.scheme}://#{host}#{port}"
  end

  defp public_host(host) when host in ["localhost", "127.0.0.1", "::1"] do
    if Application.get_env(:beep, :lan_links), do: Beep.Net.lan_ip() || host, else: host
  end

  defp public_host(host), do: host

  # The sync hub's address: BEEP_SYNC_URL, or /v1/ws on the address the phone reached
  # (BeepWeb.SyncSocket relays it to the bdb node).
  defp ws_url(conn) do
    Application.get_env(:beep, :sync_url) ||
      String.replace_prefix(address(conn, conn.host), "http", "ws") <> "/v1/ws"
  end
end
