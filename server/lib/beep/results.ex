defmodule Beep.Results do
  @moduledoc """
  Beep Test results, as the phones sync them (`Beep.Results.Result`).

  The phone is where results are made (from the watch, or a test it ran alone): it writes each to
  its bdb replica's `results` table and the hub brings it here, and the other way round. Rows are
  keyed by `id/2`, made from the account and the log's file name, so the same result from two
  phones is one row. The website lists them (`BeepWeb.ResultsPage`) and can delete one, which the
  phones then delete too.

  A user's open Results pages hear of every change, from a phone or here (`channel/1`,
  `Beep.Results.Watcher`).
  """

  import Ecto.Query

  alias Beep.Heart
  alias Beep.Repo
  alias Beep.Results.Result
  alias Beep.Results.TestType

  @doc "Where a user's open Results pages hear that their results changed (`:results_changed`)."
  def channel(user_id), do: {:results, user_id}

  @doc """
  The row id of the result whose log is `f`, for the account `owner_id`: the first 16 bytes of
  SHA-256 over `"beep-result:<owner_id>:<f>"`, as a version 8 UUID (RFC 9562's custom kind). The
  phone makes the same (`server::result_id`).
  """
  def id(owner_id, f) when is_binary(owner_id) and is_binary(f) do
    <<a::48, _::4, b::12, _::2, c::62, _::binary>> =
      :crypto.hash(:sha256, "beep-result:" <> String.downcase(owner_id) <> ":" <> f)

    Ecto.UUID.load!(<<a::48, 8::4, b::12, 2::2, c::62>>)
  end

  @doc "The user's results, newest first, as `summary/1` gives them."
  def list(user_id) do
    Repo.all(
      from r in Result,
        where: r.owner_id == ^user_id and not r.deleted,
        order_by: [desc: r.t],
        select: %{r | log: nil}
    )
    |> Enum.map(&summary/1)
  end

  @doc """
  The user's results that have a heart rate log, newest first: `{summary/1, log}` for each, for
  the Heart rate page.
  """
  def with_logs(user_id) do
    Repo.all(
      from r in Result,
        where: r.owner_id == ^user_id and not r.deleted and not is_nil(r.log),
        order_by: [desc: r.t]
    )
    |> Enum.map(&{summary(&1), &1.log})
  end

  @doc """
  The average heart rate of the hard parts of each interval session among `results` (as `list/1`
  gives them), `%{id => bpm}`, from their logs: without those that have none.
  """
  def hard_averages(user_id, results) do
    case for(r <- results, TestType.intervals?(r.kind), do: r.id) do
      [] ->
        %{}

      ids ->
        Repo.all(
          from r in Result,
            where: r.owner_id == ^user_id and r.id in ^ids and not is_nil(r.log),
            select: {r.id, r.log}
        )
        |> Enum.map(fn {id, log} -> {id, Heart.hard_average(log)} end)
        |> Enum.reject(fn {_, bpm} -> bpm == nil end)
        |> Map.new()
    end
  end

  @doc "One of the user's results, with its log, or nil."
  def get(user_id, id) do
    with {:ok, id} <- Ecto.UUID.cast(id) do
      Repo.one(from r in Result, where: r.id == ^id and r.owner_id == ^user_id and not r.deleted)
    else
      _ -> nil
    end
  end

  @doc """
  Writes a result for the user, as a phone would (the tests, and `mix run` scripts): `entry` is
  the phone's JSON of it (a map with `"f"` and `"t"`), with `opts` `:note`, `:edit`
  (`{level, shuttle}`) and `:log`.
  """
  def put(user_id, %{"f" => f, "t" => t} = entry, opts \\ []) do
    {el, es} = Keyword.get(opts, :edit) || {nil, nil}

    %Result{
      id: id(user_id, f),
      owner_id: user_id,
      f: f,
      t: t,
      entry: Jason.encode!(entry),
      el: el,
      es: es,
      note: Keyword.get(opts, :note),
      log: Keyword.get(opts, :log),
      deleted: false
    }
    |> Repo.insert!(on_conflict: :replace_all, conflict_target: :id)
    |> tap(fn _ -> changed(user_id) end)
  end

  @doc """
  Deletes one of the user's results: it's marked deleted and its log dropped, and the phones
  delete it when they next sync (and ask the watch to).
  """
  def delete(user_id, id) do
    with {:ok, id} <- Ecto.UUID.cast(id),
         {1, _} <-
           Repo.update_all(
             from(r in Result, where: r.id == ^id and r.owner_id == ^user_id and not r.deleted),
             set: [deleted: true, log: nil]
           ) do
      changed(user_id)
      :ok
    else
      _ -> {:error, :not_found}
    end
  end

  @doc """
  What the website shows of a result: `%{id, f, at (DateTime), score ("9.4", or "4 intervals"), recorded (the
  score the test recorded, when it was edited, else nil), course (m), speeds, distance (m),
  duration (s), max, avg (bpm, nil for none), note, on_phone, treadmill, late, kind (its test
  type, `Beep.Results.TestType.of/1`), type (that as text, `Beep.Results.TestType.key/1`) and
  level (where its score is in levels) and completed (how many levels or intervals were run to
  their end), for the graph}`.
  """
  def summary(%Result{} = r) do
    e =
      case Jason.decode(r.entry || "") do
        {:ok, %{} = e} -> e
        _ -> %{}
      end

    intervals = TestType.intervals?(TestType.of(e))
    edited = if r.el != nil and r.es != nil, do: "#{r.el}.#{r.es}"
    type = TestType.of(e)
    {m, p, _} = type

    recorded =
      TestType.score_text(m, whole(e["l"]), whole(e["s"]), p, e["d"])

    # The score the graph plots is the edited one, as the phone's chart.
    {level, shuttle} = if edited, do: {r.el, r.es}, else: {whole(e["l"]), whole(e["s"])}

    %{
      id: r.id,
      f: r.f,
      at: DateTime.from_unix!(r.t, :millisecond),
      score: edited || recorded,
      recorded: if(edited && edited != recorded, do: recorded),
      # (Interval training has neither a course nor a distance.)
      course: if(not intervals, do: e["m"]),
      speeds: speeds(e["p"]),
      distance: if(not intervals, do: e["d"]),
      duration: e["dur"],
      max: positive(e["max"]),
      avg: positive(e["avg"]),
      note: blank_nil(r.note),
      on_phone: String.starts_with?(r.f || "", "beepphone."),
      treadmill: is_integer(e["tm"]) and e["tm"] > 0,
      late: positive(e["late"]),
      kind: type,
      type: TestType.key(type),
      level: TestType.level_position(m, level, shuttle, p),
      # (An edited score is of whole levels.)
      completed: TestType.completed(m, level, shuttle, p, if(edited, do: nil, else: e["d"]))
    }
  end

  @doc """
  The test types of `results` (as `summary/1` gives them), in the order the phone lists them:
  `%{key, label (the filter's chip), name (the treadmill's setting in full, or nil), color}`.
  `colors` are `colors/1` of all the user's results, when these are only some of them.
  """
  def types(results, colors \\ nil) do
    colors = colors || colors(results)

    results
    |> Enum.map(& &1.kind)
    |> Enum.uniq()
    |> Enum.sort_by(&TestType.sort_key/1)
    |> Enum.map(fn {_, _, tm} = kind ->
      %{
        key: TestType.key(kind),
        label: TestType.label(kind),
        name: TestType.treadmill_label(tm),
        color: colors[kind]
      }
    end)
  end

  @doc """
  The colour of each test type in `results` (as `summary/1` gives them: all of the user's, so the
  colours are the same on every page), `%{kind => "#rrggbb"}` (`TestType.colors/1`).
  """
  def colors(results) do
    results
    |> Enum.sort_by(&{DateTime.to_unix(&1.at, :millisecond), TestType.sort_key(&1.kind)})
    |> Enum.map(& &1.kind)
    |> TestType.colors()
  end

  defp whole(n) when is_integer(n) and n >= 0, do: n
  defp whole(_), do: 0

  # The speed progression, as the phone's `Prog::json` writes it (android/src/tables.rs): a
  # preset's index, custom speeds `[start, inc]` or a table's string ("t8.5x7;9x8"), in words as
  # the phone says them (`tables::speeds_text`): "8.0, 9.0, 9.5... km/h". A preset gives its
  # first two levels, then 0.5 more a level.
  @presets %{0 => {8.0, 9.0}, 1 => {8.0, 8.5}, 2 => {8.5, 9.5}, 4 => {8.5, 9.0}}

  defp speeds(nil), do: speeds(0)
  defp speeds(3), do: "UK police test"
  defp speeds(5), do: "UK police test, printed times"

  defp speeds(n) when is_map_key(@presets, n) do
    {first, second} = @presets[n]
    say([first, second, second + 0.5])
  end

  defp speeds([start, inc]) when is_number(start) and is_number(inc),
    do: say([start, start + inc, start + 2 * inc])

  defp speeds("t" <> table) do
    first =
      table
      |> String.split(";")
      |> Enum.take(3)
      |> Enum.map(fn level -> level |> String.split("x") |> hd() |> parse_speed() end)

    "Custom table, " <> say(first)
  end

  # Alternating levels: "a2x50:0", on the speeds after the colon.
  defp speeds("a" <> _ = text) do
    case TestType.prog(text) do
      {:alternating, p, back, pct} ->
        "#{speeds_of(p)} · alternating (#{back} back, #{pct}%)"

      _ ->
        "Other speeds"
    end
  end

  # Interval training, which has no speeds: "4 × 4:00 hard, 3:00 recovery".
  defp speeds("i" <> _ = text) do
    case TestType.prog(text) do
      {:intervals, sets, work, rest, warm} ->
        "#{sets} × #{min_s(work)} hard, #{min_s(rest)} recovery" <>
          if(warm > 0, do: ", #{min_s(warm)} warm-up", else: "")

      _ ->
        "Other speeds"
    end
  end

  defp speeds(_), do: "Other speeds"

  defp min_s(s),
    do: "#{div(s, 60)}:#{s |> rem(60) |> Integer.to_string() |> String.pad_leading(2, "0")}"

  defp speeds_of({:preset, i}), do: speeds(i)
  defp speeds_of({:custom, start, inc}), do: speeds([start, inc])
  defp speeds_of({:table, text, _}), do: speeds(text)

  defp say(speeds), do: Enum.map_join(speeds, ", ", &kmh/1) <> "... km/h"

  defp parse_speed(text) do
    case Float.parse(text) do
      {v, _} -> v
      :error -> 0.0
    end
  end

  # One decimal, or two where it has them: 8.0, 8.75.
  defp kmh(n) do
    v = Float.round(n * 1.0, 2)

    if Float.round(v, 1) == v,
      do: :erlang.float_to_binary(v, decimals: 1),
      else: :erlang.float_to_binary(v, decimals: 2)
  end

  defp positive(n) when is_integer(n) and n > 0, do: n
  defp positive(_), do: nil

  defp blank_nil(nil), do: nil
  defp blank_nil(s), do: if(String.trim(s) == "", do: nil, else: s)

  @doc false
  def changed(user_id) do
    if Hologram.enabled?(),
      do: Hologram.Realtime.broadcast_action(channel(user_id), :results_changed, %{})

    :ok
  end
end
