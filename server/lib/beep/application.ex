defmodule Beep.Application do
  # See https://elixir.hexdocs.pm/Application.html
  # for more information on OTP Applications
  @moduledoc false

  use Application

  @impl true
  def start(_type, _args) do
    children = [
      BeepWeb.Telemetry,
      {Phoenix.PubSub, name: Beep.PubSub},
      {Task.Supervisor, name: Beep.TaskSupervisor},
      # The embedded bdb node, then the Ecto repo on it.
      {Bdb, bdb_options()},
      Beep.Repo,
      # The node is in this VM, so `mix ecto.migrate` (which starts only the repo) can't reach it,
      # and a node holds its data directory alone: migrations run here, on every start.
      %{id: :migrations, start: {__MODULE__, :migrate, []}, restart: :temporary},
      # Open Results pages hear of results a phone synced, not only the website's own changes.
      Beep.Results.Watcher,
      # APK builds from a branch, one at a time (Beep.Apks.Builder).
      Beep.Apks.Builder,
      BeepWeb.Endpoint
    ]

    opts = [strategy: :one_for_one, name: Beep.Supervisor]
    Supervisor.start_link(children, opts)
  end

  @doc false
  def migrate do
    for repo <- Application.fetch_env!(:beep, :ecto_repos),
        do: Ecto.Migrator.run(repo, :up, all: true)

    # Nothing to supervise: the children after this one start once it returns.
    :ignore
  end

  # config :beep, :bdb holds the node's options; `backend: :memory` (the tests') is a fresh
  # in-memory store, which config files can't build themselves.
  defp bdb_options do
    opts = Application.fetch_env!(:beep, :bdb)

    opts =
      case Keyword.get(opts, :backend) do
        :memory -> Keyword.put(opts, :backend, Bdb.Storage.Backend.Memory.new())
        _ -> opts
      end

    opts
    |> Keyword.put(:name, Beep.DB)
    # Phones are CRDT client replicas: they sync their results with this node's hub on /v1/ws,
    # with tokens from Beep.Devices. The node's listener is on loopback, on a port the OS picks;
    # phones reach it through the web port (BeepWeb.SyncSocket).
    |> Keyword.put(:crdt_clients, true)
    |> Keyword.put(:ws, ip: {127, 0, 0, 1}, port: 0)
    |> Keyword.put(:jwt, Beep.Devices.jwt_verifier())
  end

  # Tell Phoenix to update the endpoint configuration
  # whenever the application is updated.
  @impl true
  def config_change(changed, _new, removed) do
    BeepWeb.Endpoint.config_change(changed, removed)
    :ok
  end
end
