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
  @top 12
  @bottom 40

  # A gap longer than this between two readings (left out, or not read) breaks the line.
  @gap_s 10

  # The newest line, then the older ones from @older_from down to @older_to.
  @older_from 0.6
  @older_to 0.12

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

  Gives `%{w, h, plot, lines, shown, x_ticks, y_ticks, types, filter, count, total, without}`:
  `lines` oldest first (so the newest is drawn on top), each `%{id, d, score, date, test, facts,
  color, opacity, dim, width, newest}`; `shown` the same newest first, for the key; `types` the
  test types that have heart rate (`Beep.Results.types/1`); `filter` the picks still among them;
  `count` the number shown and `total` the most there could be (the filter's results with heart
  rate); `without` how many of the filter's results have no heart rate readings. The lines are
  the heart's colour, or each its test type's when they're of more than one.
  """
  def build(results, opts \\ []) do
    min_conf = if Keyword.get(opts, :low, false), do: 0, else: Heart.low_confidence()

    read =
      for {r, log} <- results do
        {r, Heart.readings(log, min_conf)}
      end

    with_hr = Enum.filter(read, fn {_, readings} -> readings != [] end)
    types = Results.types(Enum.map(with_hr, &elem(&1, 0)))
    filter = ResultsFilter.keep(Keyword.get(opts, :filter, []), Enum.map(types, & &1.key))

    of_type = fn {r, _} -> ResultsFilter.shows?(filter, r.type) end
    without = Enum.count(read, &(of_type.(&1) and elem(&1, 1) == []))
    matching = Enum.filter(with_hr, of_type)
    total = length(matching)
    count = count(Keyword.get(opts, :count), total)
    picked = Enum.take(matching, count)

    one_type? = picked |> Enum.map(fn {r, _} -> r.type end) |> Enum.uniq() |> length() <= 1

    {x_max, y_lo, y_hi} = extent(picked)
    x = fn t -> @left + t / x_max * (@w - @left - @right) end
    y = fn bpm -> @h - @bottom - (bpm - y_lo) / (y_hi - y_lo) * (@h - @top - @bottom) end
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
          color: if(one_type?, do: @heart, else: TestType.color(r.kind)),
          opacity: fmt(opacity),
          # Under another line picked in the key.
          dim: fmt(max(opacity * 0.35, 0.06)),
          width: if(i == 0, do: "2.5", else: "1.5"),
          newest: i == 0
        }
      end)

    %{
      w: @w,
      h: @h,
      plot: %{
        x: @left,
        y: @top,
        w: @w - @left - @right,
        h: @h - @top - @bottom,
        bottom: @h - @bottom
      },
      lines: Enum.reverse(shown),
      shown: shown,
      x_ticks: x_ticks(x_max, x),
      y_ticks: y_ticks(y_lo, y_hi, y),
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

  # The newest at full strength, the older ones fading evenly from @older_from to @older_to.
  defp opacity(0, _n), do: 1.0
  defp opacity(_i, 2), do: @older_from
  defp opacity(i, n), do: @older_from - (@older_from - @older_to) * (i - 1) / (n - 2)

  # The time along the bottom (to the longest test shown, at least 2 minutes) and the bpm up the
  # side (whole tens around the readings, at least 40 bpm from bottom to top).
  defp extent([]), do: {120, 60, 200}

  defp extent(picked) do
    all = Enum.flat_map(picked, &elem(&1, 1))
    {lo, hi} = all |> Enum.map(&elem(&1, 1)) |> Enum.min_max()
    t_max = all |> Enum.map(&elem(&1, 0)) |> Enum.max()

    lo = floor((lo - 5) / 10) * 10
    hi = ceil((hi + 5) / 10) * 10
    hi = max(hi, lo + 40)

    {max(t_max, 120), lo, hi}
  end

  # "M x y L x y ...", starting again (M) after a gap.
  defp path(readings, x, y) do
    readings
    |> Enum.reduce({[], nil}, fn {t, bpm}, {acc, last} ->
      cmd = if last == nil or t - last > @gap_s, do: "M", else: "L"
      {["#{cmd}#{fmt(x.(t))} #{fmt(y.(bpm))}" | acc], t}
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

  defp y_ticks(lo, hi, y) do
    step = if hi - lo > 100, do: 20, else: 10

    for bpm <- lo..hi//step do
      %{y: fmt(y.(bpm)), label: Integer.to_string(bpm)}
    end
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
