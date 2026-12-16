defmodule Beep.Results.Watcher do
  @moduledoc """
  Tells a user's open Results pages when their results changed, wherever that happened: on the
  website, or on a phone whose rows came up through the hub (`Bdb.subscribe/3` on `results`).
  """
  use GenServer

  @retry_ms 5_000

  def start_link(opts), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @impl true
  def init(opts) do
    {:ok, %{db: Keyword.get(opts, :db, Beep.DB), ref: nil}, {:continue, :subscribe}}
  end

  @impl true
  def handle_continue(:subscribe, state), do: {:noreply, subscribe(state)}

  @impl true
  def handle_info(:subscribe, state), do: {:noreply, subscribe(state)}

  def handle_info({:bdb, ref, {:change, %{changes: changes}}}, %{ref: ref} = state) do
    changes |> owners() |> Enum.each(&Beep.Results.changed/1)
    {:noreply, state}
  end

  def handle_info({:bdb, ref, {:error, _}}, %{ref: ref} = state) do
    Process.send_after(self(), :subscribe, 1_000)
    {:noreply, %{state | ref: nil}}
  end

  def handle_info(_, state), do: {:noreply, state}

  @doc false
  # The owners of the rows a change wrote (`[id, owner_id | _]` each), once each.
  def owners(changes) do
    changes
    |> Enum.flat_map(fn
      %{row: [_id, owner | _]} when is_binary(owner) -> [owner]
      _ -> []
    end)
    |> Enum.uniq()
    |> Enum.map(&uuid/1)
  end

  defp uuid(<<_::128>> = raw), do: Ecto.UUID.load!(raw)
  defp uuid(text), do: text

  # Every column but the log, so a note or an edit is heard. The log is left out to keep the
  # messages small: a log arriving with nothing else changed isn't news to the list.
  defp shape do
    "results"
    |> Bdb.Shape.table()
    |> Bdb.Shape.columns(["id", "owner_id", "f", "t", "entry", "el", "es", "note", "deleted"])
    |> Bdb.Shape.changes_only()
  end

  defp subscribe(state) do
    case Bdb.subscribe(state.db, shape()) do
      {:ok, sub} ->
        %{state | ref: sub.ref}

      {:error, _} ->
        Process.send_after(self(), :subscribe, @retry_ms)
        %{state | ref: nil}
    end
  end
end
