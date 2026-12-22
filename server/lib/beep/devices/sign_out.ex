defmodule Beep.Devices.SignOut do
  @moduledoc """
  A phone sign-in that ended: `how` is `"unlinked"` (Unlink on the Phones page) or `"signed_out"`
  (the phone's own Sign out). It keeps the device's id and key hash, so the phone that held the key
  hears which, and when, the next time it asks for a token (`Beep.Devices.token/3`), and the
  device's name and app, so the Phones page can list it.
  """

  use Ecto.Schema

  @primary_key {:id, :binary_id, autogenerate: true}
  @foreign_key_type :binary_id
  schema "device_sign_outs" do
    field :device_id, :binary_id
    field :key_hash, :binary, redact: true
    field :name, :string
    field :app, :string
    field :app_version, :string
    field :how, :string
    field :signed_in_at, :utc_datetime
    belongs_to :user, Beep.Accounts.User

    timestamps(type: :utc_datetime, updated_at: false)
  end
end
