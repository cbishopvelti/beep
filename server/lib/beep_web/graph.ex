defmodule BeepWeb.Graph do
  @moduledoc """
  The Graph page's chart, worked out on the server (`BeepWeb.GraphPage` draws it as SVG): a dot a
  result, over time across and up a level axis (`Beep.Results.TestType.level_position/4`: 7.5 of
  10 halfway up level 7) or a heart rate one (`metrics/0`), coloured by test type, as the phone's
  progress chart (android/src/ui/chart.rs, `progress_scale_in`, `Metric`). Results whose dots would cover each other share
  one, a slice each.

  Dates are in this computer's time zone, as the Results page's.
  """

  alias Beep.Heart
  alias Beep.Results.TestType
  alias BeepWeb.ResultsFilter

  # The chart's size in SVG units; the page scales it to its width.
  @w 800
  @h 360
  @left 34
  @right 14
  # Room at the right for the zones' names, and a number's height.
  @right_zones 32
  @label_h 15
  @top 12
  @bottom 30

  # A dot's radius, and what each more result in it adds, up to the biggest.
  @dot 6
  @dot_more 1.5
  @dot_most 11

  @day 86_400

  # What goes up in levels, not bpm.
  @by_level ["level", "levels"]

  @doc """
  The chips of what it goes up by, in order: `{metric, label}`. Level is the score; levels, how many
  levels were completed, or intervals; time, how long it all took, in minutes. The average is of all of a test,
  interval training's warm-up and recoveries with it; the hard part's is of its hard parts alone,
  and a beep test's own average, which is hard all the way.
  """
  def metrics do
    [
      {"level", "Level"},
      {"levels", "Levels"},
      {"time", "Time"},
      {"average", "♥ Average"},
      {"hard", "♥ Hard part"},
      {"max", "♥ Max"}
    ]
  end

  @doc "What the chart's numbers are in."
  def unit("level"), do: "level"
  def unit("levels"), do: "levels completed"
  def unit("time"), do: "minutes"
  def unit(_), do: "bpm"

  @doc """
  `results` with how far up each goes by `metric`, `value`, and without those it has none for: no
  level (interval training) or no heart rate. `hard` is `Beep.Results.hard_averages/2`.
  """
  def by(results, metric, hard \\ %{}) do
    for r <- results, value = value(metric, r, hard), do: Map.put(r, :value, value)
  end

  defp value("level", r, _), do: if(not TestType.intervals?(r.kind), do: r.level)
  defp value("levels", r, _), do: r.completed

  defp value("time", r, _),
    do: if(is_integer(r.duration) and r.duration > 0, do: r.duration / 60)

  defp value("max", r, _), do: r.max

  defp value("hard", r, hard),
    do: if(TestType.intervals?(r.kind), do: hard[r.id], else: r.avg)

  defp value("average", r, _), do: r.avg

  @doc "The chips of the dates it covers, in order: `{range, label}`."
  def ranges do
    [
      {"month", "1 month"},
      {"3months", "3 months"},
      {"6months", "6 months"},
      {"year", "1 year"},
      {"all", "All time"}
    ]
  end

  defp days("month"), do: 31
  defp days("3months"), do: 92
  defp days("6months"), do: 183
  defp days("year"), do: 365
  defp days(_), do: nil

  @doc """
  The dates the chart covers, `{from, to}` in Unix seconds, or nil for all of them: a chip's last
  days up to `now`; with `"custom"`, from the start of the day `from` (`"2026-12-01"`) to the end of
  the day `to`, either left open (empty) going to the results' first or last.
  """
  def window("custom", from, to, now) do
    a = day_start(from)
    b = day_start(to)

    case {a, b} do
      {nil, nil} -> nil
      {a, nil} -> {a, max(now, a + @day - 1)}
      {nil, b} -> {0, b + @day - 1}
      {a, b} when a <= b -> {a, b + @day - 1}
      {a, b} -> {b, a + @day - 1}
    end
  end

  def window(range, _from, _to, now) do
    case days(range) do
      nil -> nil
      d -> {now - d * @day, now}
    end
  end

  @doc """
  The chart of `results` (as `Beep.Results.summary/1` gives them) with the types `filter` picks
  (`BeepWeb.ResultsFilter`), over `window` (`window/4`): `%{width, height, count, dots, x_ticks,
  y_ticks, plot, from, to}`. `dots` are `%{ids, x, y, r, color, slices, lines, title}`, oldest
  first; `from` and `to` are the dates it covers, `"2026-12-01"`, for the date boxes.

  A dot is one result, `color` its test type's, or several that would lie over one another (the
  middle of one under another), a bit bigger: then `slices` has a slice of it for each, `%{d,
  color}` (`d` an SVG path), and `lines` the lines (their outer ends, `%{x, y}`, from its middle)
  between those of the same type, whose colour alone wouldn't tell them apart. `results` are all
  of the user's, which the colours go by (`Beep.Results.colors/1`).

  `opts`: `:metric` is what it goes up by (`metrics/0`, `"level"` by itself), with `:hard` for
  `"hard"` (`by/3`). By a heart rate, `:max_hr`, the user's maximum (`Beep.Accounts.max_heart_rate/1`),
  gives `zones`, the heart rate zones that begin on the chart, as `BeepWeb.HeartChart`'s: `%{zone,
  y, bpm, name}`. It goes down far enough to have the one its lowest dot is in.
  """
  def build(results, filter, window, opts \\ []) do
    metric = Keyword.get(opts, :metric, "level")
    hard = Keyword.get(opts, :hard, %{})

    zones =
      if metric in ["time" | @by_level], do: [], else: Heart.zones(Keyword.get(opts, :max_hr))

    colors = Beep.Results.colors(results)

    shown =
      results
      |> by(metric, hard)
      |> Enum.filter(&ResultsFilter.shows?(filter, &1.type))
      |> Enum.filter(fn r -> in_window?(window, unix(r)) end)
      |> Enum.sort_by(&{unix(&1), &1.value})

    {x0, x1} = x_range(shown, window)
    {y0, y1} = y_range(shown, metric, zones)
    zones = for {_, bpm} = z <- zones, bpm > y0, bpm < y1, do: z
    right = if zones == [], do: @right, else: @right_zones
    px = fn t -> @left + (t - x0) / max(x1 - x0, 1) * (@w - @left - right) end
    py = fn l -> @top + (1 - (l - y0) / max(y1 - y0, 1.0e-9)) * (@h - @top - @bottom) end

    dots =
      shown
      |> Enum.map(&%{x: px.(unix(&1)), y: py.(&1.value), results: [&1]})
      |> together()
      |> Enum.map(&dot(&1, colors, metric))

    %{
      width: @w,
      height: @h,
      plot: %{left: @left, right: @w - right, top: @top, bottom: @h - @bottom},
      count: length(shown),
      dots: dots,
      x_ticks: for({t, label} <- x_ticks(x0, x1), do: %{x: round1(px.(t)), label: label}),
      y_ticks:
        for(
          l <- y_ticks(y0, y1, metric),
          clear_of?(zones, l, py),
          do: %{y: round1(py.(l)), label: Integer.to_string(l)}
        ),
      zones:
        for {zone, bpm} <- zones do
          %{zone: zone, y: round1(py.(bpm)), bpm: Integer.to_string(ceil(bpm)), name: "Z#{zone}"}
        end,
      from: box_dates(shown, window) |> elem(0),
      to: box_dates(shown, window) |> elem(1)
    }
  end

  # The dots with those that lie over one another made one, at the middle of its results, over and
  # over until none do (one made of two is bigger, and may reach a third).
  defp together(dots) do
    joined =
      Enum.reduce(dots, [], fn dot, done ->
        case Enum.split_while(done, &(not over?(&1, dot))) do
          {_, []} -> [dot | done]
          {before, [other | rest]} -> before ++ [join(other, dot) | rest]
        end
      end)
      |> Enum.reverse()

    if length(joined) == length(dots), do: joined, else: together(joined)
  end

  # Whether the middle of one is under the other.
  defp over?(a, b) do
    reach = max(radius(length(a.results)), radius(length(b.results)))
    (a.x - b.x) ** 2 + (a.y - b.y) ** 2 <= reach ** 2
  end

  defp join(a, b) do
    {n, m} = {length(a.results), length(b.results)}
    mid = fn u, v -> (u * n + v * m) / (n + m) end
    %{x: mid.(a.x, b.x), y: mid.(a.y, b.y), results: a.results ++ b.results}
  end

  defp radius(n), do: min(@dot + (n - 1) * @dot_more, @dot_most)

  defp dot(%{x: x, y: y, results: results}, colors, metric) do
    # A type's slices side by side, its oldest first.
    results = Enum.sort_by(results, &{TestType.sort_key(&1.kind), unix(&1)})
    n = length(results)
    r = radius(n)
    # The outer end of slice i's start: from the bottom round clockwise, so of two the first is
    # the left half.
    edge = fn i ->
      a = :math.pi() * (0.5 + 2 * i / n)
      %{x: round1(x + r * :math.cos(a)), y: round1(y + r * :math.sin(a))}
    end

    slices =
      for {result, i} <- Enum.with_index(results), n > 1 do
        {a, b} = {edge.(i), edge.(i + 1)}

        %{
          d: "M#{round1(x)} #{round1(y)}L#{a.x} #{a.y}A#{r} #{r} 0 0 1 #{b.x} #{b.y}Z",
          color: colors[result.kind]
        }
      end

    lines =
      for {result, i} <- Enum.with_index(results),
          n > 1,
          result.type == Enum.at(results, i - 1).type,
          do: edge.(i)

    %{
      ids: Enum.map(results, & &1.id),
      x: round1(x),
      y: round1(y),
      r: r,
      color: colors[hd(results).kind],
      slices: slices,
      lines: lines,
      title: Enum.map_join(results, "\n", &title(&1, metric))
    }
  end

  defp title(r, "level"),
    do: "#{r.score} · #{short_date(unix(r))} · #{TestType.label(r.kind)}"

  defp title(r, "levels"),
    do:
      "#{r.value} #{if r.value == 1, do: "level", else: "levels"} completed · #{r.score} · " <>
        "#{short_date(unix(r))} · #{TestType.label(r.kind)}"

  defp title(r, "time"),
    do:
      "#{BeepWeb.ResultsPage.duration(r.duration)} · #{r.score} · #{short_date(unix(r))} · " <>
        TestType.label(r.kind)

  defp title(r, _metric),
    do: "#{r.value} bpm · #{r.score} · #{short_date(unix(r))} · #{TestType.label(r.kind)}"

  # What the date boxes say: the window's first and last days, or the results' when it's open.
  defp box_dates([], nil), do: {nil, nil}
  defp box_dates(shown, nil), do: {iso_date(unix(hd(shown))), iso_date(unix(List.last(shown)))}
  defp box_dates([], {0, b}), do: {nil, iso_date(b)}
  defp box_dates([first | _], {0, b}), do: {iso_date(unix(first)), iso_date(b)}
  defp box_dates(_shown, {a, b}), do: {iso_date(a), iso_date(b)}

  defp in_window?(nil, _t), do: true
  defp in_window?({a, b}, t), do: a <= t and t <= b

  defp unix(r), do: DateTime.to_unix(r.at)

  # Across: the window, or from the first result to the last (a day either side on one day).
  defp x_range([first | _], {0, b}), do: widen({unix(first), b})
  defp x_range([], {0, b}), do: {b - 31 * @day, b}
  defp x_range(_shown, {a, b}), do: {a, b}
  defp x_range([], nil), do: {0, @day}

  defp x_range(shown, nil) do
    t0 = shown |> Enum.map(&unix/1) |> Enum.min()
    t1 = shown |> Enum.map(&unix/1) |> Enum.max()
    if t1 - t0 < @day, do: {t0 - @day, t1 + @day}, else: {t0, t1}
  end

  defp widen({a, b}) when b - a < @day, do: {a - @day, b}
  defp widen(range), do: range

  # Up: whole levels with at least half a level of room above and below, never under 0; a heart
  # rate, tens with at least 5 bpm.
  defp y_range([], metric, _) when metric in @by_level, do: {0, 10}
  defp y_range([], "time", _), do: {0, 10}
  defp y_range([], _, _), do: {100, 200}

  # Minutes, in fives when they span more than ten.
  defp y_range(shown, "time", _) do
    {lo, hi} = shown |> Enum.map(& &1.value) |> Enum.min_max()
    step = if hi - lo > 10, do: 5, else: 1
    {trunc(max(lo - 0.5, 0) / step) * step, ceil((hi + 0.5) / step) * step}
  end

  defp y_range(shown, metric, _) when metric in @by_level do
    levels = Enum.map(shown, & &1.value)
    lo = trunc(Float.floor(max(Enum.min(levels) - 0.5, 0.0)))
    hi = trunc(Float.ceil(Enum.max(levels) + 0.5))
    if hi <= lo, do: {lo, lo + 1}, else: {lo, hi}
  end

  defp y_range(shown, _, zones) do
    {lo, hi} = shown |> Enum.map(& &1.value) |> Enum.min_max()
    # The start of the zone the lowest is in, so its line is on the chart.
    zone = zones |> Enum.map(&trunc(elem(&1, 1))) |> Enum.filter(&(&1 < lo)) |> List.last()
    lo = min(lo - 5, (zone || lo) - 1)
    {max(div(lo, 10), 0) * 10, div(hi + 14, 10) * 10}
  end

  # Whether a number on the side is clear of the zones' own.
  defp clear_of?(zones, value, py),
    do: Enum.all?(zones, fn {_, bpm} -> abs(py.(bpm) - py.(value)) >= @label_h end)

  # A line a level, or every other one past 12 levels; each 10 bpm, or 20 past 120.
  defp y_ticks(y0, y1, "time") do
    step = Enum.find([1, 2, 5, 10, 20, 30], 60, &((y1 - y0) / &1 <= 8))
    Enum.filter(y0..y1, &(rem(&1, step) == 0))
  end

  defp y_ticks(y0, y1, metric) when metric in @by_level do
    step = if y1 - y0 > 12, do: 2, else: 1
    Enum.filter(y0..y1, &(rem(&1, step) == 0))
  end

  defp y_ticks(y0, y1, _) do
    step = if y1 - y0 > 120, do: 20, else: 10
    Enum.filter(y0..y1, &(rem(&1, step) == 0))
  end

  # Days, weeks or months, so that there are at most 7, each at the start of its day or month.
  @steps [
    {:day, 1},
    {:day, 2},
    {:day, 7},
    {:day, 14},
    {:month, 1},
    {:month, 2},
    {:month, 3},
    {:month, 6},
    {:month, 12},
    {:month, 24},
    {:month, 60}
  ]

  defp x_ticks(x0, x1) do
    span = (x1 - x0) / @day
    step = Enum.find(@steps, List.last(@steps), &(span / step_days(&1) <= 7))
    year_label = local_date(x0) |> elem(0) != local_date(x1) |> elem(0)

    step
    |> tick_dates(local_date(x0), local_date(x1))
    |> Enum.map(fn date -> {day_start(date), tick_label(step, date, year_label)} end)
    |> Enum.filter(fn {t, _} -> t >= x0 and t <= x1 end)
  end

  defp step_days({:day, n}), do: n
  defp step_days({:month, n}), do: n * 30.4

  defp tick_dates({:day, n}, from, to) do
    first = Date.from_erl!(from)
    last = Date.from_erl!(to)
    # A week's ticks fall on Mondays.
    first = if n >= 7, do: Date.add(first, rem(8 - Date.day_of_week(first), 7)), else: first

    first
    |> Stream.iterate(&Date.add(&1, n))
    |> Enum.take_while(&(Date.compare(&1, last) != :gt))
    |> Enum.map(&Date.to_erl/1)
  end

  defp tick_dates({:month, n}, {y, m, _}, {y1, m1, _}) do
    {y, m}
    |> Stream.iterate(fn {y, m} -> if m == 12, do: {y + 1, 1}, else: {y, m + 1} end)
    |> Enum.take_while(fn {yy, mm} -> {yy, mm} <= {y1, m1} end)
    |> Enum.filter(fn {_, mm} -> rem(mm - 1, n) == 0 end)
    |> Enum.map(fn {yy, mm} -> {yy, mm, 1} end)
  end

  @months ~w(Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec)

  defp tick_label({:month, n}, {y, _, _}, _) when n >= 12, do: Integer.to_string(y)
  defp tick_label({:month, _}, {y, 1, _}, true), do: "Jan #{y}"
  defp tick_label({:month, _}, {_, m, _}, _), do: Enum.at(@months, m - 1)
  defp tick_label({:day, _}, {_, m, d}, _), do: "#{d} #{Enum.at(@months, m - 1)}"

  defp short_date(t) do
    {y, m, d} = local_date(t)
    "#{d} #{Enum.at(@months, m - 1)} #{y}"
  end

  defp local_date(t) do
    {date, _} = :calendar.system_time_to_local_time(t, :second)
    date
  end

  defp iso_date(t), do: t |> local_date() |> Date.from_erl!() |> Date.to_iso8601()

  # The Unix time of a day's local midnight: from "2026-12-01" or {2026, 12, 1}; nil for none.
  defp day_start(date) when is_binary(date) do
    case Date.from_iso8601(date) do
      {:ok, d} -> day_start(Date.to_erl(d))
      _ -> nil
    end
  end

  defp day_start({_, _, _} = date) do
    utc =
      case :calendar.local_time_to_universal_time_dst({date, {0, 0, 0}}) do
        [first | _] ->
          first

        # A midnight the clocks skip: an hour on.
        [] ->
          date |> then(&{&1, {1, 0, 0}}) |> :calendar.local_time_to_universal_time_dst() |> hd()
      end

    :calendar.datetime_to_gregorian_seconds(utc) - 62_167_219_200
  end

  defp day_start(_), do: nil

  defp round1(v), do: Float.round(v * 1.0, 1)
end
