defmodule Beep.Devices.SignIn do
  @moduledoc """
  A pending way for a phone to sign in: `kind` is `"code"` (the website shows a code and a QR code
  for a signed-in user) or `"magic"` (the phone asked for an emailed link and polls until it is
  opened). `code_hash` is the hash of the code or of the emailed link's token, `poll_hash` that of
  the secret the phone polls with. Each is used once and expires after ten minutes.
  """

  use Ecto.Schema

  @primary_key {:id, :binary_id, autogenerate: true}
  @foreign_key_type :binary_id
  schema "device_sign_ins" do
    field :kind, :string
    field :code_hash, :binary, redact: true
    field :poll_hash, :binary, redact: true
    field :device_name, :string
    field :approved_at, :utc_datetime
    field :used_at, :utc_datetime
    field :expires_at, :utc_datetime
    belongs_to :user, Beep.Accounts.User

    timestamps(type: :utc_datetime)
  end
end
