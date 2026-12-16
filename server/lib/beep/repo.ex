defmodule Beep.Repo do
  use Ecto.Repo,
    otp_app: :beep,
    adapter: Ecto.Adapters.Bdb

  @doc """
  `transact/2`, run again when its commit loses to another transaction's (40001). bdb's
  `strong` tables are serializable, so two transactions that touch the same rows or scan the
  same range can't both commit, and bdb leaves it to the caller to run the loser again
  (`Bdb.retryable?/1`). Up to `attempts` runs in all. Inside another transaction it's just
  `transact/2`: the outer one is what has to run again.
  """
  def transact_retrying(fun, opts \\ [], attempts \\ 3) do
    transact(fun, opts)
  rescue
    e in Postgrex.Error ->
      if e.postgres[:code] == :serialization_failure and attempts > 1 and not in_transaction?(),
        do: transact_retrying(fun, opts, attempts - 1),
        else: reraise(e, __STACKTRACE__)
  end
end
