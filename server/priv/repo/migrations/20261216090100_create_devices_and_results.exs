defmodule Beep.Repo.Migrations.CreateDevicesAndResults do
  use Ecto.Migration

  @strong "WITH (consistency = 'strong', replicas = 3)"

  # The phone's tables come from priv/client_schema, which the phone runs too: replicas and the
  # hub match columns by id, so both must run the same statements in the same order.
  @synced ~w(results)

  def up do
    # Signed-in phones. A device key is a long random secret the phone keeps; only its hash is
    # stored. Tokens for the sync hub are minted from it (Beep.Devices). `app` and `app_version`
    # are the Android package and version the phone signed in from.
    create table(:devices, primary_key: false, options: @strong) do
      add :id, :binary_id, primary_key: true
      add :user_id, references(:users, type: :binary_id, on_delete: :delete_all), null: false
      add :name, :string, null: false
      add :key_hash, :binary, null: false
      add :last_seen_at, :utc_datetime
      add :app, :string
      add :app_version, :string

      timestamps(type: :utc_datetime)
    end

    create index(:devices, [:user_id])
    create unique_index(:devices, [:key_hash])

    # Codes the Phones page shows that are still to be typed on a phone (`kind` "code").
    create table(:device_sign_ins, primary_key: false, options: @strong) do
      add :id, :binary_id, primary_key: true
      add :kind, :string, null: false
      add :user_id, references(:users, type: :binary_id, on_delete: :delete_all)
      add :code_hash, :binary
      add :poll_hash, :binary
      add :device_name, :string
      add :approved_at, :utc_datetime
      add :used_at, :utc_datetime
      add :expires_at, :utc_datetime, null: false

      timestamps(type: :utc_datetime)
    end

    create unique_index(:device_sign_ins, [:code_hash])

    # Each phone sign-in that ended (Beep.Devices.SignOut): unlinked on the Phones page or signed
    # out on the phone, so that phone hears why at its next token.
    create table(:device_sign_outs, primary_key: false, options: @strong) do
      add :id, :binary_id, primary_key: true
      add :user_id, references(:users, type: :binary_id, on_delete: :delete_all), null: false
      add :device_id, :binary_id, null: false
      add :key_hash, :binary, null: false
      add :name, :string
      add :app, :string
      add :app_version, :string
      add :how, :string, null: false
      add :signed_in_at, :utc_datetime

      timestamps(type: :utc_datetime, updated_at: false)
    end

    create index(:device_sign_outs, [:device_id])
    create index(:device_sign_outs, [:user_id])

    for statement <- client_statements(), do: execute(statement)

    # Phones sync as the `authenticated` role, with the user's id as `bdb.uid()`: the hub sends
    # and merges only the rows these policies let them see.
    execute "CREATE ROLE authenticated"

    for table <- @synced do
      create index(table, [:owner_id])
      execute "GRANT SELECT, INSERT, UPDATE, DELETE ON #{table} TO authenticated"
      execute "ALTER TABLE #{table} ENABLE ROW LEVEL SECURITY"

      execute "CREATE POLICY own ON #{table} USING (owner_id = bdb.uid()::uuid) " <>
                "WITH CHECK (owner_id = bdb.uid()::uuid)"
    end
  end

  def down do
    for table <- Enum.reverse(@synced), do: drop(table(table))
    execute "DROP ROLE authenticated"
    drop table(:device_sign_outs)
    drop table(:device_sign_ins)
    drop table(:devices)
  end

  defp client_statements do
    :beep
    |> Application.app_dir("priv/client_schema/001_results.sql")
    |> File.read!()
    |> String.split(~r/;\s*$/m)
    |> Enum.map(&strip_comments/1)
    |> Enum.reject(&(&1 == ""))
  end

  defp strip_comments(sql) do
    sql
    |> String.split("\n")
    |> Enum.reject(&String.starts_with?(String.trim_leading(&1), "--"))
    |> Enum.join("\n")
    |> String.trim()
  end
end
