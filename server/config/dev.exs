import Config

# The embedded bdb node keeps its data in priv/bdb/dev (git-ignored).
config :beep, :bdb, data_dir: Path.expand("../priv/bdb/dev", __DIR__)

config :beep, Beep.Repo,
  stacktrace: true,
  show_sensitive_data_on_connection_error: true,
  pool_size: 10

# For development, we disable any cache and enable
# debugging and code reloading.
config :beep, BeepWeb.Endpoint,
  # On the local network, so a phone on the same Wi-Fi can sign in and sync. Set
  # DEV_LOCAL_ONLY=1 to keep it to this machine.
  http: [
    ip:
      if(System.get_env("DEV_LOCAL_ONLY") in [nil, "", "0"],
        do: {0, 0, 0, 0},
        else: {127, 0, 0, 1}
      )
  ],
  check_origin: false,
  code_reloader: true,
  debug_errors: true,
  secret_key_base: "Ue0m3D8b3vS+0qJ4Zr5mN1x7Q2cWfLh9TgYkAaBp6sRdV0uXjHnKoPiEwCzMyF4T",
  watchers: [
    esbuild: {Esbuild, :install_and_run, [:beep, ~w(--sourcemap=inline --watch)]},
    tailwind: {Tailwind, :install_and_run, [:beep, ~w(--watch)]}
  ]

# The Phones page offers the phone app built from this checkout (the beep repo; bin/ensure-android-apk
# builds it, which clawswap runs). And the phone addresses that last paired and connected over
# Wi-Fi, filled in next time.
config :beep, Beep.Apps,
  checkout: Path.expand("../..", __DIR__),
  adb_addresses_path: Path.expand("../tmp/adb-addresses.json", __DIR__)

# clawswap's page for this project (its session's name, from clawswap.exs at the repo root). The
# layouts load priv/static/dev/clawswap.js with it: a footer bar with the branch, Branches and
# Pull, shown only while clawswap runs this project. Use localhost, not 127.0.0.1: the framed page
# needs its SameSite=Lax cookie. Opened at this machine's network address, the bar asks clawswap at
# that address instead; another device signs in to clawswap with the code "Sign in a device"
# shows on clawswap's front page. CLAWSWAP_URL= (empty) turns the bar off.
config :beep, :clawswap, System.get_env("CLAWSWAP_URL", "http://localhost:27390/p/beep")

# Enable dev routes for the mailbox
config :beep, dev_routes: true

# Do not include metadata nor timestamps in development logs
config :logger, :default_formatter, format: "[$level] $message\n"

# Set a higher stacktrace during development. Avoid configuring such
# in production as building large stacktraces may be expensive.
config :phoenix, :stacktrace_depth, 20

# Initialize plugs at runtime for faster development compilation
config :phoenix, :plug_init_mode, :runtime

config :phoenix_live_view,
  # Include debug annotations and locations in rendered markup.
  # Changing this configuration will require mix clean and a full recompile.
  debug_heex_annotations: true,
  debug_attributes: true,
  # Enable helpful, but potentially expensive runtime checks
  enable_expensive_runtime_checks: true

# Disable swoosh api client as it is only required for production adapters.
config :swoosh, :api_client, false

# The Phones page says this machine's local network address when it was opened as localhost,
# which a phone can't reach.
config :beep, :lan_links, true
