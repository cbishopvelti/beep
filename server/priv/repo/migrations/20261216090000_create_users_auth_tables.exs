defmodule Beep.Repo.Migrations.CreateUsersAuthTables do
  use Ecto.Migration

  @strong "WITH (consistency = 'strong', replicas = 3)"

  def change do
    # bdb has no citext: Beep.Accounts.User stores the email lowercased instead.
    # Both tables are strong (Paxos) and name their replica count, so a second node only
    # needs joining (spec: "Ready for a cluster").
    create table(:users, primary_key: false, options: @strong) do
      add :id, :binary_id, primary_key: true
      add :email, :string, null: false
      add :hashed_password, :string
      add :confirmed_at, :utc_datetime

      timestamps(type: :utc_datetime)
    end

    create unique_index(:users, [:email])

    create table(:users_tokens, primary_key: false, options: @strong) do
      add :id, :binary_id, primary_key: true
      add :user_id, references(:users, type: :binary_id, on_delete: :delete_all), null: false
      add :token, :binary, null: false
      add :context, :string, null: false
      add :sent_to, :string
      add :authenticated_at, :utc_datetime

      timestamps(type: :utc_datetime, updated_at: false)
    end

    create index(:users_tokens, [:user_id])
    create unique_index(:users_tokens, [:context, :token])
  end
end
