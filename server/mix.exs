defmodule Beep.MixProject do
  use Mix.Project

  def project do
    [
      app: :beep,
      version: "0.1.0",
      elixir: "~> 1.19",
      elixirc_paths: elixirc_paths(Mix.env()),
      start_permanent: Mix.env() == :prod,
      aliases: aliases(),
      deps: deps(),
      compilers: [:phoenix_live_view] ++ Mix.compilers() ++ [:hologram],
      listeners: [Phoenix.CodeReloader]
    ]
  end

  # Configuration for the OTP application.
  #
  # Type `mix help compile.app` for more information.
  def application do
    [
      mod: {Beep.Application, []},
      extra_applications: [:logger, :runtime_tools]
    ]
  end

  def cli do
    [
      preferred_envs: [precommit: :test]
    ]
  end

  # Specifies which paths to compile per environment. Hologram pages, layouts and their
  # middleware live in app/.
  defp elixirc_paths(:test), do: ["app", "lib", "test/support"]
  defp elixirc_paths(_), do: ["app", "lib"]

  # bdb is a checkout next to the beep repo (../../bdb from here) unless BDB_PATH, in the environment
  # or in web/.env, points elsewhere. A relative BDB_PATH is from web/; ~ is the home folder.
  defp bdb_path do
    case System.get_env("BDB_PATH") || dotenv("BDB_PATH") do
      nil -> Path.expand("../../bdb", __DIR__)
      "" -> Path.expand("../../bdb", __DIR__)
      path -> Path.expand(path, __DIR__)
    end
  end

  # One key from web/.env (config/runtime.exs reads the rest; this runs before any config).
  defp dotenv(key) do
    with {:ok, text} <- File.read(Path.join(__DIR__, ".env")) do
      text
      |> String.split("\n")
      |> Enum.map(&String.trim/1)
      |> Enum.map(&String.replace_prefix(&1, "export ", ""))
      |> Enum.flat_map(fn line ->
        case String.split(line, "=", parts: 2) do
          [k, v] ->
            if String.trim(k) == key,
              do: [
                v
                |> String.split(" #")
                |> hd()
                |> String.trim()
                |> String.trim("\"")
                |> String.trim("'")
              ],
              else: []

          _ ->
            []
        end
      end)
      |> List.last()
    else
      _ -> nil
    end
  end

  # Specifies your project dependencies.
  #
  # Type `mix help deps` for examples and options.
  defp deps do
    [
      {:bcrypt_elixir, "~> 3.0"},
      {:phoenix, "~> 1.8.17"},
      {:phoenix_ecto, "~> 4.5"},
      {:ecto_sql, "~> 3.13"},
      # bdb, embedded in this app, through its in-process Ecto adapter. See README.md.
      {:bdb_ecto, path: Path.join(bdb_path(), "elixir/bdb_ecto")},
      {:hologram, "~> 0.12.8"},
      {:phoenix_html, "~> 4.1"},
      {:phoenix_live_reload, "~> 1.2", only: :dev},
      {:phoenix_live_view, "~> 1.2.0"},
      {:lazy_html, ">= 0.1.0", only: :test},
      {:phoenix_live_dashboard, "~> 0.9.1"},
      {:esbuild, "~> 0.10", runtime: Mix.env() == :dev},
      {:tailwind, "~> 0.5", runtime: Mix.env() == :dev},
      {:heroicons,
       github: "tailwindlabs/heroicons",
       tag: "v2.2.0",
       sparse: "optimized",
       app: false,
       compile: false,
       depth: 1},
      {:daisyui,
       github: "saadeghi/daisyui",
       tag: "v5.5.20",
       sparse: "packages/bundle",
       app: false,
       compile: false,
       depth: 1},
      {:swoosh, "~> 1.16"},
      {:gen_smtp, "~> 1.2"},
      {:req, "~> 0.5"},
      {:telemetry_metrics, "~> 1.0"},
      {:telemetry_poller, "~> 1.0"},
      {:gettext, "~> 1.1"},
      # The QR code that pairs a phone with adb over Wi-Fi (the Phones page).
      {:eqrcode, "~> 0.3"},
      {:jason, "~> 1.2"},
      {:bandit, "~> 1.5"}
    ]
  end

  # Aliases are shortcuts or tasks specific to the current project.
  # For example, to install project dependencies and perform other setup tasks, run:
  #
  #     $ mix setup
  #
  # See the documentation for `Mix` for more info on aliases.
  defp aliases do
    [
      setup: ["deps.get", "ecto.setup", "assets.setup", "assets.build"],
      # Migrations run when the app starts (Beep.Application), so this only seeds.
      "ecto.setup": ["run priv/repo/seeds.exs"],
      "assets.setup": ["tailwind.install --if-missing", "esbuild.install --if-missing"],
      "assets.build": ["compile", "tailwind beep", "esbuild beep"],
      "assets.deploy": [
        "tailwind beep --minify",
        "esbuild beep --minify",
        "phx.digest"
      ],
      precommit: ["compile --warnings-as-errors", "deps.unlock --unused", "format", "test"]
    ]
  end
end
