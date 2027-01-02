defmodule Beep.Heart do
  @moduledoc """
  The heart rate in a result's log, for the Heart rate page (`BeepWeb.HeartPage`).

  A log is the watch's CSV (docs/DEVELOPMENT.md, and `android/src/beeplog.rs`, which reads it
  on the phone): a `start,<ms>,<tz>,<course>[,<speeds>]` line, then a line a second,
  `<t s>,<bpm>,<confidence>,<level>,<shuttle>,<distance m>[,<gps speed>,<lat>,<lon>]`, with
  `clock,<s>` lines where the watch's clock was set, and an `end,<t>,...` line once the test is
  over. `readings/2` takes from it what the phone's result chart draws (`beeplog::hr_series`):
  every reading above 0 bpm with at least the confidence asked for, from 0 to 6 hours in and up
  to 300 bpm, none at the end's time or after, in time order.

  The end's own sample is left out: until watch app 0.0.34 it held the heart rate of the moment
  Stop or Finish was pressed, stamped with the time the test stopped (a pause's, or when the
  watch's menu was opened), so a test paused and then finished on the phone ended in a cliff.
  """

  @doc "The confidence, 0 to 100, below which the phone leaves a reading out unless asked."
  def low_confidence, do: 50

  # As the phone's chart: a test is never longer, nor a heart rate higher.
  @longest_s 6 * 3600
  @highest_bpm 300

  # The percentage of the maximum each zone begins at, as the phone's (heart.rs, ZONE_FROM).
  @zone_from [50, 60, 70, 80, 90]

  @doc """
  Where the five heart rate zones begin for a maximum of `max` bpm: `[{zone, bpm}]`, none without
  a maximum. Half a percent under 50, 60, 70, 80 and 90%, since the phone rounds the percentage
  before it says which zone a heart rate is in.
  """
  def zones(max) when is_integer(max) and max > 0 do
    for {from, i} <- Enum.with_index(@zone_from, 1), do: {i, max * (from - 0.5) / 100}
  end

  def zones(_max), do: []

  @doc """
  The heart rate readings in a log, `[{seconds since the start, bpm}]` in time order, leaving
  out those with a confidence below `min_confidence`.
  """
  def readings(log, min_confidence \\ 0)

  def readings(log, min_confidence) when is_binary(log) do
    lines = String.split(log, ["\r\n", "\n"], trim: true)
    end_t = Enum.find_value(lines, &end_time/1)

    lines
    |> Enum.flat_map(&reading(&1, min_confidence))
    |> Enum.filter(fn {t, _} -> end_t == nil or t < end_t end)
    |> Enum.sort_by(fn {t, _} -> t end)
  end

  def readings(_log, _min_confidence), do: []

  defp end_time("end," <> rest) do
    case rest |> String.split(",") |> hd() |> number() do
      t when is_number(t) -> t
      _ -> nil
    end
  end

  defp end_time(_), do: nil

  defp reading(line, min_confidence) do
    with [t, bpm, conf | _] <- String.split(line, ","),
         t when is_number(t) <- number(t),
         bpm when is_number(bpm) <- number(bpm),
         conf when is_number(conf) <- number(conf),
         true <- bpm > 0 and bpm <= @highest_bpm and t >= 0 and t <= @longest_s,
         true <- conf >= min_confidence do
      [{t, bpm}]
    else
      _ -> []
    end
  end

  defp number(text) do
    case Float.parse(String.trim(text)) do
      {n, ""} -> n
      _ -> nil
    end
  end

  @doc """
  The average heart rate over interval training's hard parts alone, in whole bpm: without the
  warm-up before them (level 0) and the recoveries (shuttle 1), nor the last when it was stopped
  before its end, unless it's all there is: its heart rate was still climbing. Every reading above 0 counts, as
  in the watch's average of all of it and the phone's `beeplog::hard_average`. nil with no
  readings. Give it an interval session's log only.
  """
  def hard_average(log) when is_binary(log) do
    lines = String.split(log, ["\r\n", "\n"], trim: true)
    # (A hard part is over once its recovery began.)
    over = for line <- lines, [{_, level, 1}] <- [sample(line)], do: level
    to = Enum.max(over, fn -> :all end)

    # (An atom is more than any number.)
    bpms =
      for line <- lines,
          [{_, bpm}] <- [reading(line, 0)],
          [{_, level, 0}] when level >= 1 and level <= to <- [sample(line)],
          do: bpm

    if bpms != [], do: round(Enum.sum(bpms) / length(bpms))
  end

  def hard_average(_log), do: nil

  @doc """
  Where each level starts in a log, and where the test stopped: `{[{level, start s}], {end s,
  level, shuttle}}`, for drawing a test by level (`BeepWeb.HeartChart`). A level starts at its
  first sample (the first at 0), as the phone's level rows (`beeplog::level_rows`); the stop is
  the `end` line's, or the last sample's when there's none. A step back of alternating levels is
  part of the level it comes after. `nil` for a log without samples.
  """
  def levels(log) when is_binary(log) do
    lines = String.split(log, ["\r\n", "\n"], trim: true)
    stop = Enum.find_value(lines, &end_line/1)

    samples =
      lines
      |> Enum.flat_map(&sample/1)
      |> Enum.filter(fn {t, _, _} -> stop == nil or t <= elem(stop, 0) end)
      |> Enum.sort_by(&elem(&1, 0))

    case samples do
      [] ->
        nil

      [{_, first, _} | _] ->
        starts =
          samples
          |> Enum.chunk_by(&elem(&1, 1))
          |> Enum.map(fn [{t, level, _} | _] -> {level, t} end)
          |> List.replace_at(0, {first, 0.0})
          |> new_levels()

        {t, level, shuttle} = List.last(samples)
        {starts, stop || {t, level, shuttle}}
    end
  end

  def levels(_log), do: nil

  # Without the levels stepped back to: only each past every one before it.
  defp new_levels([{first, _} = start | rest]) do
    {new, _} =
      Enum.flat_map_reduce(rest, first, fn {level, _} = at, highest ->
        if level > highest, do: {[at], level}, else: {[], highest}
      end)

    [start | new]
  end

  defp end_line("end," <> rest) do
    with [t, level, shuttle | _] <- String.split(rest, ","),
         t when is_number(t) <- number(t),
         level when is_number(level) <- number(level),
         shuttle when is_number(shuttle) <- number(shuttle) do
      {t, trunc(level), trunc(shuttle)}
    else
      _ -> nil
    end
  end

  defp end_line(_), do: nil

  defp sample(line) do
    with [t, _bpm, _conf, level, shuttle | _] <- String.split(line, ","),
         t when is_number(t) <- number(t),
         level when is_number(level) <- number(level),
         shuttle when is_number(shuttle) <- number(shuttle),
         true <- t >= 0 and t <= @longest_s and level >= 0 do
      [{t, trunc(level), trunc(shuttle)}]
    else
      _ -> []
    end
  end
end
