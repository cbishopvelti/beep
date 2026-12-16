defmodule BeepWeb.Endpoint do
  use Phoenix.Endpoint, otp_app: :beep

  # The session will be stored in the cookie and signed,
  # this means its contents can be read but not tampered with.
  # Set :encryption_salt if you would also like to encrypt it.
  @session_options [
    store: :cookie,
    key: "_beep_key",
    signing_salt: "q7Wm2Bxe",
    same_site: "Lax"
  ]

  socket "/live", Phoenix.LiveView.Socket,
    websocket: [connect_info: [session: @session_options]],
    longpoll: [connect_info: [session: @session_options]]

  # Serve at "/" the static files from "priv/static" directory.
  plug Plug.Static,
    at: "/",
    from: :beep,
    gzip: not code_reloading?,
    only: BeepWeb.static_paths(),
    raise_on_missing_only: code_reloading?

  # Code reloading can be explicitly enabled under the
  # :code_reloader configuration of your endpoint.
  if code_reloading? do
    socket "/phoenix/live_reload/socket", Phoenix.LiveReloader.Socket
    plug Phoenix.LiveReloader
    plug Phoenix.CodeReloader
    plug Phoenix.Ecto.CheckRepoStatus, otp_app: :beep
  end

  plug Plug.RequestId
  # bdb's sync API, /v1/ws, which phones sync over: relayed to the node's own listener.
  plug BeepWeb.SyncSocket
  plug Plug.Telemetry, event_prefix: [:phoenix, :endpoint]

  plug Plug.Parsers,
    parsers: [:urlencoded, {:multipart, length: 200_000_000}, :json],
    pass: ["*/*"],
    json_decoder: Phoenix.json_library()

  plug Plug.MethodOverride
  plug Plug.Head
  plug Plug.Session, @session_options
  # Hologram's pages (app/) first, sharing Phoenix's session, then Phoenix's routes, which
  # include sign-in. Hologram's client pings with HEAD, so Plug.Head comes before it (above).
  plug Hologram.Router
  plug BeepWeb.Router
end
