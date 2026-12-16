import Config

# In dev, settings such as BEEP_REPO and PORT can live in server/.env
# (git-ignored; copy .env.example). Lines are KEY=value, optionally quoted or after `export`;
# `#` starts a comment. A variable already set in the environment wins.
if config_env() == :dev do
  env_file = Path.expand("../.env", __DIR__)

  if File.exists?(env_file) do
    for line <- File.stream!(env_file),
        line = String.trim(line),
        line != "" and not String.starts_with?(line, "#"),
        [key, value] <- [String.split(String.replace_prefix(line, "export ", ""), "=", parts: 2)],
        key = String.trim(key),
        System.get_env(key) == nil do
      value = String.trim(value)

      value =
        case value do
          <<q, rest::binary>> when q in [?", ?'] -> String.trim_trailing(rest, <<q>>)
          _ -> value |> String.split(" #", parts: 2) |> hd() |> String.trim()
        end

      System.put_env(key, value)
    end
  end
end

# config/runtime.exs is executed for all environments, including
# during releases. It is executed after compilation and before the
# system starts, so it is typically used to load production configuration
# and secrets from environment variables or elsewhere. Do not define
# any compile-time configuration in here, as it won't be applied.
# The block below contains prod specific runtime configuration.

# ## Using releases
#
# If you use `mix release`, you need to explicitly enable the server
# by passing the PHX_SERVER=true when you start it:
#
#     PHX_SERVER=true bin/beep start
#
# Alternatively, you can use `mix phx.gen.release` to generate a `bin/server`
# script that automatically sets the env var above.
if System.get_env("PHX_SERVER") do
  config :beep, BeepWeb.Endpoint, server: true
end

config :beep, BeepWeb.Endpoint, http: [port: String.to_integer(System.get_env("PORT", "4017"))]

# A second dev server beside the first: its own port (PORT) and its own database.
if config_env() == :dev and System.get_env("BDB_DATA_DIR") do
  config :beep, :bdb, data_dir: System.get_env("BDB_DATA_DIR")
end

# Phones sync over /v1/ws on the web port. They are told BEEP_SYNC_URL when it is set (e.g.
# wss://beep.example.com/v1/ws behind a TLS proxy), else ws(s)://<the address they reached>/v1/ws.
if config_env() != :test do
  config :beep, :sync_url, System.get_env("BEEP_SYNC_URL")

  # Anyone may register while this is 1; the first account always can (Beep.Accounts).
  config :beep, :open_registration, System.get_env("BEEP_OPEN_REGISTRATION") == "1"

  # The Apps page: where the phone app's versions are kept, the beep checkout they're built from
  # (dev builds from this one), and whether it runs adb (BEEP_ADB=0 turns it off).
  if dir = System.get_env("BEEP_APK_DIR"), do: config(:beep, Beep.Apks, dir: dir)

  builder =
    [
      repo: System.get_env("BEEP_REPO"),
      bdb: System.get_env("BEEP_BDB"),
      rust_targets: System.get_env("BEEP_RUST_TARGETS")
    ]
    |> Enum.reject(fn {_k, v} -> v in [nil, ""] end)

  if builder != [], do: config(:beep, Beep.Apks.Builder, builder)

  if System.get_env("BEEP_ADB") == "0", do: config(:beep, Beep.Apps, adb: false)
  if adb = System.get_env("ADB"), do: config(:beep, Beep.Apps, adb_path: adb)
end

if config_env() == :dev do
  # Reload browser tabs when matching files change.
  config :beep, BeepWeb.Endpoint,
    live_reload: [
      web_console_logger: true,
      patterns: [
        # Static assets, except user uploads
        ~r"priv/static/(?!uploads/).*\.(js|css|png|jpeg|jpg|gif|svg)$"E,
        # Gettext translations
        ~r"priv/gettext/.*\.po$"E,
        # Router, Controllers, LiveViews and LiveComponents
        ~r"lib/beep_web/router\.ex$"E,
        ~r"lib/beep_web/(controllers|live|components)/.*\.(ex|heex)$"E
      ]
    ]
end

if config_env() == :prod do
  config :beep, :bdb,
    data_dir:
      System.get_env("BDB_DATA_DIR") ||
        raise("""
        environment variable BDB_DATA_DIR is missing.
        It is the directory the embedded bdb node keeps its data in, for example /var/lib/beep/bdb
        """)

  config :beep, Beep.Repo, pool_size: String.to_integer(System.get_env("POOL_SIZE") || "10")

  # The secret key base is used to sign/encrypt cookies and other secrets.
  # A default value is used in config/dev.exs and config/test.exs but you
  # want to use a different value for prod and you most likely don't want
  # to check this value into version control, so we use an environment
  # variable instead.
  secret_key_base =
    System.get_env("SECRET_KEY_BASE") ||
      raise """
      environment variable SECRET_KEY_BASE is missing.
      You can generate one by calling: mix phx.gen.secret
      """

  host = System.get_env("PHX_HOST") || "example.com"

  config :beep, BeepWeb.Endpoint,
    url: [host: host, port: 443, scheme: "https"],
    http: [
      # Enable IPv6 and bind on all interfaces.
      # Set it to  {0, 0, 0, 0, 0, 0, 0, 1} for local network only access.
      # See the documentation on https://bandit.hexdocs.pm/Bandit.html#t:options/0
      # for details about using IPv6 vs IPv4 and loopback vs public addresses.
      ip: {0, 0, 0, 0, 0, 0, 0, 0}
    ],
    secret_key_base: secret_key_base

  # ## SSL Support
  #
  # To get SSL working, you will need to add the `https` key
  # to your endpoint configuration:
  #
  #     config :beep, BeepWeb.Endpoint,
  #       https: [
  #         ...,
  #         port: 443,
  #         cipher_suite: :strong,
  #         keyfile: System.get_env("SOME_APP_SSL_KEY_PATH"),
  #         certfile: System.get_env("SOME_APP_SSL_CERT_PATH")
  #       ]
  #
  # The `cipher_suite` is set to `:strong` to support only the
  # latest and more secure SSL ciphers. This means old browsers
  # and clients may not be supported. You can set it to
  # `:compatible` for wider support.
  #
  # `:keyfile` and `:certfile` expect an absolute path to the key
  # and cert in disk or a relative path inside priv, for example
  # "priv/ssl/server.key". For all supported SSL configuration
  # options, see https://plug.hexdocs.pm/Plug.SSL.html#configure/1
  #
  # We also recommend setting `force_ssl` in your config/prod.exs,
  # ensuring no data is ever sent via http, always redirecting to https:
  #
  #     config :beep, BeepWeb.Endpoint,
  #       force_ssl: [hsts: true]
  #
  # Check `Plug.SSL` for all available options in `force_ssl`.

  # ## Sending email (sign-in links, phone sign-in, email changes)
  #
  # Through any SMTP server, such as Resend (smtp.resend.com, user "resend", an API key as the
  # password) or Brevo (smtp-relay.brevo.com):
  #
  #     SMTP_HOST=smtp.resend.com
  #     SMTP_PORT=587                  # 587 = STARTTLS (default), 465 = TLS from the start
  #     SMTP_USERNAME=resend
  #     SMTP_PASSWORD=re_...
  #     MAIL_FROM=noreply@example.com
  #     MAIL_FROM_NAME="Beep Test"     # optional, the default
  #
  # Without SMTP_HOST, emails are written to the log instead (docker logs), so a server that
  # can't send mail can still be signed in to by whoever reads its log.
  case System.get_env("SMTP_HOST") do
    relay when is_binary(relay) and relay != "" ->
      port = String.to_integer(System.get_env("SMTP_PORT") || "587")

      # Check the server's certificate against the system's CA store.
      verify = [
        versions: [:"tlsv1.2", :"tlsv1.3"],
        verify: :verify_peer,
        cacerts: :public_key.cacerts_get(),
        server_name_indication: String.to_charlist(relay),
        depth: 99,
        customize_hostname_check: [
          match_fun: :public_key.pkix_verify_hostname_match_fun(:https)
        ]
      ]

      tls =
        if port == 465,
          do: [ssl: true, tls: :never, sockopts: verify],
          else: [ssl: false, tls: :always, tls_options: verify]

      config :beep,
             Beep.Mailer,
             [
               adapter: Swoosh.Adapters.SMTP,
               relay: relay,
               port: port,
               username: System.get_env("SMTP_USERNAME"),
               password: System.get_env("SMTP_PASSWORD"),
               auth: if(System.get_env("SMTP_USERNAME") in [nil, ""], do: :never, else: :always),
               retries: 2,
               no_mx_lookups: true
             ] ++ tls

    _ ->
      config :beep, Beep.Mailer, adapter: Swoosh.Adapters.Logger, log_full_email: true
  end

  config :beep, :mail_from, {
    System.get_env("MAIL_FROM_NAME") || "Beep Test",
    System.get_env("MAIL_FROM") || "noreply@#{host}"
  }
end
