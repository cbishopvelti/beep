defmodule Beep.Repo.Migrations.AddMaxHeartRateToUsers do
  use Ecto.Migration

  # The maximum heart rate in the phone app's Settings, bpm, as the phone last said it
  # (Beep.Accounts.keep_max_heart_rate/2); null until one has.
  def change do
    alter table(:users) do
      add :max_heart_rate, :integer
    end
  end
end
