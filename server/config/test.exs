import Config

# Only in tests, remove the complexity from the password hashing algorithm
config :bcrypt_elixir, :log_rounds, 1

# Tests run on an in-memory bdb node, and each test in a sandbox transaction.
config :beep, :bdb, backend: :memory

config :beep, Beep.Repo,
  pool: Ecto.Adapters.SQL.Sandbox,
  pool_size: System.schedulers_online() * 2

# We don't run a server during test. If one is required,
# you can enable the server option below.
config :beep, BeepWeb.Endpoint,
  http: [ip: {127, 0, 0, 1}, port: 4002],
  secret_key_base: "c9sV1nWm4Qx7Lp2Rk8Zt5Yb3Hd6Jf0Ga1Ue4Io7Pq2Ws5Ex8Rc3Tv6Bn9Mz0Ky1A",
  server: false

# The phone app's versions go in a folder of the test run's own (test/test_helper.exs).
config :beep, Beep.Apks, dir: Path.join(System.tmp_dir!(), "beep-test-apks")
config :beep, Beep.Apps, adb_reach_timeout: 200

# In test we don't send emails
config :beep, Beep.Mailer, adapter: Swoosh.Adapters.Test

# Disable swoosh api client as it is only required for production adapters
config :swoosh, :api_client, false

# Print only warnings and errors during test
config :logger, level: :warning

# Initialize plugs at runtime for faster test compilation
config :phoenix, :plug_init_mode, :runtime

# Enable helpful, but potentially expensive runtime checks
config :phoenix_live_view,
  enable_expensive_runtime_checks: true

# Sort query params output of verified routes for robust url comparisons
config :phoenix,
  sort_verified_routes_query_params: true

# Test requests come to www.example.com, which emailed links may use (BeepWeb.LinkBase).
config :beep, :link_hosts, ["www.example.com"]
