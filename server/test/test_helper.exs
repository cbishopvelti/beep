# The phone app's versions (Beep.Apks) go in a folder of this run's own.
File.rm_rf!(Beep.Apks.dir())
ExUnit.start()
Ecto.Adapters.SQL.Sandbox.mode(Beep.Repo, :manual)
