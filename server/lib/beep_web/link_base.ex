defmodule BeepWeb.LinkBase do
  @moduledoc """
  The address an emailed link (a sign-in, a phone's approval, an email change) starts with.

  It's the address the request came to (`request_base/1`), so a link asked for from a phone on
  the Wi-Fi opens there. But those come from the request's `Host` and
  `X-Forwarded-Host` headers, which whoever sends the request chooses, and an email goes to
  someone else: a request naming another host would mail the account's owner a link that hands
  its token to that host. So the address is only used when its host is one this server answers
  at: the configured URL's host, this machine's own names
  and addresses (localhost, the LAN address), or one in `config :beep, :link_hosts`. Any
  other gets the configured URL.
  """

  @doc """
  The address the request came to (`http://192.168.1.20:4017`), from the proxy's
  `X-Forwarded-Proto` and `X-Forwarded-Host` when there is one, else the request's own.
  """
  def request_base(conn) do
    configured = BeepWeb.Endpoint.url()
    proto = forwarded(conn, "x-forwarded-proto")
    host = forwarded(conn, "x-forwarded-host") || conn.host

    cond do
      URI.parse(configured).host == host ->
        configured

      proto in ["https", "http"] ->
        "#{proto}://#{host}"

      true ->
        default_port = if conn.scheme == :https, do: 443, else: 80
        port = if conn.port == default_port, do: "", else: ":#{conn.port}"
        "#{conn.scheme}://#{conn.host}#{port}"
    end
  end

  # The first value of a forwarded header (proxies in a chain append theirs after a comma).
  defp forwarded(conn, header) do
    case Plug.Conn.get_req_header(conn, header) do
      [value | _] ->
        case value |> String.split(",") |> hd() |> String.trim() do
          "" -> nil
          first -> first
        end

      [] ->
        nil
    end
  end

  @doc "`base` when its host is this server's, else the endpoint's configured URL."
  def trusted(base) do
    if trusted_host?(URI.parse(base).host), do: base, else: BeepWeb.Endpoint.url()
  end

  @doc "Whether `host` is one of this server's own addresses."
  def trusted_host?(nil), do: false

  def trusted_host?(host) do
    host = host |> String.downcase() |> String.trim_trailing(".")
    host in hosts()
  end

  defp hosts do
    [URI.parse(BeepWeb.Endpoint.url()).host] ++
      ["localhost", "127.0.0.1", "::1"] ++
      own_names() ++ own_addresses() ++ Application.get_env(:beep, :link_hosts, [])
  end

  # The machine's hostname, as a LAN client may use it (chris-computer, chris-computer.local).
  defp own_names do
    case :inet.gethostname() do
      {:ok, name} ->
        name = name |> to_string() |> String.downcase()
        [name, name <> ".local"]

      _ ->
        []
    end
  end

  defp own_addresses do
    case :inet.getifaddrs() do
      {:ok, ifs} ->
        for {_name, opts} <- ifs, {:addr, ip} <- opts, do: ip |> :inet.ntoa() |> to_string()

      _ ->
        []
    end
  end
end
