defmodule BeepWeb.HeartChart do
  @moduledoc """
  The Heart rate page's chart (`BeepWeb.HeartPage`), worked out on the server: each result's
  heart rate over the test (`Beep.Heart.readings/2`) as an SVG path in one box, bpm up the side
  and minutes since the start along the bottom, the newest result's line solid and each older
  one fainter. Everything in it is plain text and numbers, since the page's state goes to the
  browser.
  """

  alias Beep.Heart
  alias Beep.Results
  alias Beep.Results.TestType
  alias BeepWeb.ResultsFilter

  # The SVG's own units (it scales to the page's width), and the box the lines are drawn in.
  @w 800
  @h 340
  @left 44
  @right 12
  # Room at the right for the zones' names, when there are any.
  @right_zones 28
  @top 12
  @bottom 40

  # A gap longer than this between two readings (left out, or not read) breaks the line.
  @gap_s 10

  # The newest line at full strength, each older one a step fainter, evenly down to @oldest for
  # the oldest shown, and never more than @most_step a line (so a few lines fade gently).
  @oldest 0.2
  @most_step 0.15

  # Two numbers up the side closer than this would run into one another.
  @label_h 13

  # The heart's colour (Tailwind's rose-500), for the lines when they're all one test type.
  @heart "#f43f5e"

  @doc "The number of results shown until another is picked."
  def default_count, do: 5

  @doc """
  The chart for results with logs (`Beep.Results.with_logs/1`, newest first). `opts`:
  `:count` (the newest that many; anything but a whole number from 1 is the default, and more
  than there are is all of them), `:filter` (the test type filter's picks, `Beep.Results`
  type keys, none for every type: `BeepWeb.ResultsFilter`) and `:low` (true: readings below
  `Beep.Heart.low_confidence/0` too).

  `:colors` are the test types' colours, `Beep.Results.colors/1` of all the user's results (of these
  when not given).

  `:max_hr` is the user's maximum heart rate (`Beep.Accounts.max_heart_rate/1`): with one, `zones`
  are the heart rate zones that begin within the chart, each `%{zone, y, bpm, name}` (`bpm` the
  first whole heart rate in it), and `y_ticks` has only the round numbers under and over theirs.

  With `:by_level` true, each test is drawn by level rather than by time (`along_levels/3`).

  Gives `%{w, h, plot, lines, shown, x_ticks, x_label, bands, by_level, y_ticks, zones, types,
  filter, count, total, without}`:
  `lines` oldest first (so the newest is drawn on top), each `%{id, d, score, date, test, facts,
  color, opacity, dim, width, newest}`; `shown` the same newest first, for the key; `types` the
  test types that have heart rate (`Beep.Results.types/1`); `filter` the picks still among them;
  `count` the number shown and `total` the most there could be (the filter's results with heart
  rate); `without` how many of the filter's results have no heart rate readings. The lines are
  the heart's colour, or each its test type's when they're of more than one.
  """
  def build(results, opts \\ []) do
    min_conf = if Keyword.get(opts, :low, false), do: 0, else: Heart.low_confidence()

    by_level = Keyword.get(opts, :by_level, false)

    read =
      for {r, log} <- results do
        {r, Heart.readings(log, min_conf), log}
      end

    with_hr = Enum.filter(read, fn {_, readings, _} -> readings != [] end)

    colors =
      Keyword.get_lazy(opts, :colors, fn -> Results.colors(Enum.map(results, &elem(&1, 0))) end)

    types = Results.types(Enum.map(with_hr, &elem(&1, 0)), colors)
    filter = ResultsFilter.keep(Keyword.get(opts, :filter, []), Enum.map(types, & &1.key))

    of_type = fn {r, _, _} -> ResultsFilter.shows?(filter, r.type) end
    without = Enum.count(read, &(of_type.(&1) and elem(&1, 1) == []))
    matching = Enum.filter(with_hr, of_type)
    total = length(matching)
    count = count(Keyword.get(opts, :count), total)

    # Each one's readings as `{t, along, bpm}`: along the bottom by time, or by level.
    picked =
      for {r, readings, log} <- Enum.take(matching, count) do
        {r, if(by_level, do: along_levels(readings, log, r.kind), else: in_time(readings))}
      end

    one_type? = picked |> Enum.map(fn {r, _} -> r.type end) |> Enum.uniq() |> length() <= 1

    {{x0, x1}, y_lo, y_hi} = extent(picked, by_level)
    y = fn bpm -> @h - @bottom - (bpm - y_lo) / (y_hi - y_lo) * (@h - @top - @bottom) end
    zones = zones(Keyword.get(opts, :max_hr), y_lo, y_hi)
    right = if zones == [], do: @right, else: @right_zones
    x = fn v -> @left + (v - x0) / (x1 - x0) * (@w - @left - right) end
    n = length(picked)

    shown =
      picked
      |> Enum.with_index()
      |> Enum.map(fn {{r, readings}, i} ->
        opacity = opacity(i, n)

        %{
          id: r.id,
          d: path(readings, x, y),
          score: r.score,
          date: BeepWeb.ResultsPage.short_date(r.at),
          test: TestType.label(r.kind),
          facts: facts(r),
          color: if(one_type?, do: @heart, else: colors[r.kind]),
          opacity: fmt(opacity),
          # Under another line picked in the key.
          dim: fmt(max(opacity * 0.35, 0.06)),
          # Thinner as they fade, 2.5 for the newest to 1.5 at @oldest.
          width: fmt(1.5 + (opacity - @oldest) / (1 - @oldest)),
          newest: i == 0
        }
      end)

    %{
      w: @w,
      h: @h,
      plot: %{
        x: @left,
        y: @top,
        w: @w - @left - right,
        h: @h - @top - @bottom,
        bottom: @h - @bottom
      },
      lines: Enum.reverse(shown),
      shown: shown,
      x_ticks: if(by_level, do: level_ticks(x1, x), else: x_ticks(x1, x)),
      bands: if(by_level, do: bands(x1, x), else: []),
      x_label: if(by_level, do: "level", else: "minutes from the start"),
      by_level: by_level,
      y_ticks: y_ticks(y_lo, y_hi, zones, y),
      zones:
        for {zone, bpm} <- zones do
          %{zone: zone, y: fmt(y.(bpm)), bpm: Integer.to_string(ceil(bpm)), name: "Z#{zone}"}
        end,
      types: types,
      filter: filter,
      count: count,
      total: total,
      without: without
    }
  end

  # The count asked for, from 1 to the total (at least 1, even with none).
  defp count(n, total) when is_integer(n) and n >= 1, do: min(n, max(total, 1))
  defp count(_n, total), do: count(default_count(), total)

  # The newest (0) at 1, each older one the same step fainter.
  defp opacity(0, _n), do: 1.0
  defp opacity(i, n), do: 1.0 - i * min((1.0 - @oldest) / (n - 1), @most_step)

  defp in_time(readings), do: for({t, bpm} <- readings, do: {t, t, bpm})

  # The readings along a level axis: each level of the test stretched or squeezed to one level's
  # width, so tests with different timings line up level by level. A whole level runs from its
  # start to the next one's; the last runs from its start to where the test stopped, its level
  # and the share of its shuttles run (`TestType.level_position/4`: 9 and 4 of 11 shuttles is
  # 9.36). Readings outside every level are left out: the warm-up's before intervals, level 0.
  defp along_levels(readings, log, {m, p, _}) do
    case run_levels(Heart.levels(log)) do
      nil ->
        []

      {starts, {stop_t, stop_level, stop_shuttle}} ->
        {last_level, last_t} = List.last(starts)

        # (An interval's hard part and recovery aren't as long as each other: how far into the
        # last one it stopped goes by the time the one before took.)
        stop =
          case {p, Enum.take(starts, -2)} do
            {{:intervals, _, _, _, _}, [{_, t0}, {_, t1}]} when t1 > t0 ->
              last_level + min((stop_t - last_t) / (t1 - t0), 1.0)

            _ ->
              TestType.level_position(m, stop_level, stop_shuttle, p)
          end

        # A last level with no shuttle run still gets a sliver, so its readings have room.
        last = {last_level, last_t, stop_t, max(stop, last_level + 0.02)}

        spans =
          starts
          |> Enum.chunk_every(2, 1, :discard)
          |> Enum.map(fn [{level, t0}, {next, t1}] -> {level, t0, t1, max(next, level + 1)} end)
          |> Kernel.++([last])

        Enum.flat_map(readings, fn {t, bpm} ->
          case Enum.find(spans, fn {_, t0, t1, _} -> t >= t0 and t <= t1 end) do
            {level, t0, t1, to} when t1 > t0 ->
              [{t, level + (t - t0) / (t1 - t0) * (to - level), bpm}]

            {level, _, _, _} ->
              [{t, level, bpm}]

            nil ->
              []
          end
        end)
    end
  end

  defp run_levels(nil), do: nil

  defp run_levels({starts, stop}) do
    case Enum.reject(starts, fn {level, _} -> level < 1 end) do
      [] -> nil
      starts -> {starts, stop}
    end
  end

  # Along the bottom: the time to the longest test shown (at least 2 minutes), or levels from 1
  # to past the furthest (at least to 3). Up the side: whole tens around the readings, at least
  # 40 bpm from bottom to top.
  defp extent(picked, by_level) do
    all = Enum.flat_map(picked, &elem(&1, 1))

    x =
      case {all, by_level} do
        {[], true} -> {1, 3}
        {[], false} -> {0, 120}
        {_, true} -> {1, max(ceil(all |> Enum.map(&elem(&1, 1)) |> Enum.max()), 3)}
        {_, false} -> {0, max(all |> Enum.map(&elem(&1, 1)) |> Enum.max(), 120)}
      end

    {lo, hi} =
      case all do
        [] -> {60, 200}
        _ -> all |> Enum.map(&elem(&1, 2)) |> Enum.min_max()
      end

    lo = floor((lo - 5) / 10) * 10
    hi = ceil((hi + 5) / 10) * 10
    {x, lo, max(hi, lo + 40)}
  end

  # "M x y L x y ...", starting again (M) after a gap in time.
  defp path(points, x, y) do
    points
    |> Enum.reduce({[], nil}, fn {t, along, bpm}, {acc, last} ->
      cmd = if last == nil or t - last > @gap_s, do: "M", else: "L"
      {["#{cmd}#{fmt(x.(along))} #{fmt(y.(bpm))}" | acc], t}
    end)
    |> elem(0)
    |> Enum.reverse()
    |> Enum.join(" ")
  end

  # A tick every 1, 2, 5, 10 or 15 minutes, whichever gives at most 10.
  defp x_ticks(x_max, x) do
    minutes = x_max / 60
    step = Enum.find([1, 2, 5, 10, 15, 30], 60, &(minutes / &1 <= 10))

    for m <- 0..floor(minutes)//step do
      %{x: fmt(x.(m * 60)), label: Integer.to_string(m)}
    end
  end

  # A level's number in the middle of its width.
  defp level_ticks(x1, x) do
    for level <- 1..(x1 - 1)//1 do
      %{x: fmt(x.(level + 0.5)), label: Integer.to_string(level)}
    end
  end

  # Every other level shaded, as the phone's result chart: `%{x, w}`.
  defp bands(x1, x) do
    for level <- 2..(x1 - 1)//2 do
      %{x: fmt(x.(level)), w: fmt(x.(level + 1) - x.(level))}
    end
  end

  # The zones that begin between the chart's bottom and top, neither included.
  defp zones(max, lo, hi), do: for({_, bpm} = z <- Heart.zones(max), bpm > lo, bpm < hi, do: z)

  defp y_ticks(lo, hi, zones, y) do
    step = if hi - lo > 100, do: 20, else: 10

    for bpm <- lo..hi//step,
        clear_of?(zones, bpm, y) do
      %{y: fmt(y.(bpm)), label: Integer.to_string(bpm)}
    end
  end

  # Whether a round number has its place beside the zones' numbers: past them all, with room.
  defp clear_of?([], _bpm, _y), do: true

  defp clear_of?(zones, bpm, y) do
    {{_, first}, {_, last}} = {hd(zones), List.last(zones)}

    (bpm < first and y.(bpm) - y.(first) >= @label_h) or
      (bpm > last and y.(last) - y.(bpm) >= @label_h)
  end

  defp facts(r) do
    [
      r.duration && BeepWeb.ResultsPage.duration(r.duration),
      r.avg && "avg #{r.avg}",
      r.max && "max #{r.max} bpm"
    ]
    |> Enum.filter(& &1)
    |> Enum.join(" · ")
  end

  defp fmt(n) when is_integer(n), do: Integer.to_string(n)

  defp fmt(n) do
    rounded = Float.round(n * 1.0, 2)

    if rounded == Float.round(rounded),
      do: rounded |> trunc() |> Integer.to_string(),
      else: Float.to_string(rounded)
  end
end
