defmodule BeepWeb.LocalOnly do
  @moduledoc """
  Lets through only requests made on this machine or its local network, not ones that came in
  through a proxy (told apart by the `X-Forwarded-*` headers it adds). For `/dev/mailbox`, which
  shows every emailed sign-in link, and for running adb and builds from the Phones page
  (`local_request?/1`, which takes a Hologram request too).
  """
  import Plug.Conn

  @forwarded ["x-forwarded-for", "x-forwarded-host", "x-forwarded-proto", "forwarded"]

  def init(opts), do: opts

  def call(conn, _opts) do
    if local_request?(conn) do
      conn
    else
      conn |> send_resp(404, "Not found") |> halt()
    end
  end

  @doc "Whether a request (a `Plug.Conn` or Hologram's server struct) is local and not proxied."
  def local_request?(%Plug.Conn{} = conn) do
    Enum.all?(@forwarded, &(get_req_header(conn, &1) == [])) and local_addr?(conn.remote_ip)
  end

  def local_request?(server) do
    not Enum.any?(@forwarded, &Hologram.Server.get_request_header(server, &1)) and
      local_ip?(server.ip)
  end

  defp local_ip?(ip) when is_binary(ip) do
    case :inet.parse_address(String.to_charlist(ip)) do
      {:ok, addr} -> local_addr?(addr)
      _ -> false
    end
  end

  defp local_ip?(_), do: false

  defp local_addr?({127, _, _, _}), do: true
  defp local_addr?({10, _, _, _}), do: true
  defp local_addr?({172, b, _, _}), do: b in 16..31
  defp local_addr?({192, 168, _, _}), do: true
  defp local_addr?({0, 0, 0, 0, 0, 0, 0, 1}), do: true

  defp local_addr?({0, 0, 0, 0, 0, 0xFFFF, a, b}),
    do: local_addr?({div(a, 256), rem(a, 256), div(b, 256), rem(b, 256)})

  # IPv6 unique local (fc00::/7) and link-local (fe80::/10).
  defp local_addr?({a, _, _, _, _, _, _, _}),
    do: Bitwise.band(a, 0xFE00) == 0xFC00 or Bitwise.band(a, 0xFFC0) == 0xFE80

  defp local_addr?(_), do: false
end
