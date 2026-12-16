defmodule Beep.Results.Result do
  @moduledoc """
  A Beep Test result (`results`, available, synced with the phones through bdb's hub; the
  columns are `priv/client_schema/001_results.sql`'s). `entry` is the result as recorded, the
  JSON the phone's `results.json` keeps; `el` and `es` an edited score; `note` the phone's note;
  `log` the heart rate log (the watch's CSV). Deletes are soft (`deleted`), so a phone that
  still has the result offline deletes it too when it next syncs, rather than bringing it back.
  """
  use Ecto.Schema

  @primary_key {:id, :binary_id, autogenerate: false}
  schema "results" do
    field :owner_id, :binary_id
    field :f, :string
    field :t, :integer
    field :entry, :string
    field :el, :integer
    field :es, :integer
    field :note, :string
    field :log, :string
    field :deleted, :boolean, default: false
  end
end
