defmodule Beep.Devices.Device do
  @moduledoc """
  A signed-in phone: its name, the hash of the key it gets tokens with, and the app it signed in
  from (`app`, its Android package, and `app_version`), which phones older than that don't send.
  """

  use Ecto.Schema

  @primary_key {:id, :binary_id, autogenerate: true}
  @foreign_key_type :binary_id
  schema "devices" do
    field :name, :string
    field :key_hash, :binary, redact: true
    field :last_seen_at, :utc_datetime
    field :app, :string
    field :app_version, :string
    belongs_to :user, Beep.Accounts.User

    timestamps(type: :utc_datetime)
  end
end
