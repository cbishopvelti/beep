defmodule BeepWeb.HeartChart do
  @moduledoc """
  The Heart rate page's chart (`BeepWeb.HeartPage`), worked out on the server: each result's
  heart rate over the test (`Beep.Heart.readings/2`) as an SVG path in one box, bpm up the side
  and minutes since the start along the bottom, the newest result's line solid and each older
  one fainter. Everything in it is plain text and numbers, since the page's state goes to the
  browser.
  """

  alias Beep.Heart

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

  @doc "How many of the newest results the page offers to show; `0` is all of them."
  def counts, do: [3, 5, 10, 0]

  @doc "The number of results shown until another is picked."
  def default_count, do: 5

  @doc """
  The chart for results with logs (`Beep.Results.with_logs/1`, newest first). `opts`:
  `:count` (the newest that many, 0 for all), `:type` (a `type_key/1`, or nil for every type)
  and `:low` (true: readings below `Beep.Heart.low_confidence/0` too).

  Gives `%{w, h, plot, lines, x_ticks, y_ticks, x_label, types, shown, without}`: `lines` oldest
  first (so the newest is drawn on top), each `%{id, d, score, date, test, facts, opacity, dim,
  width, newest}`; `types` the test types that have heart rate, `%{key, label, count}`, most
  results first; `shown` the lines newest first, for the key; `without` how many of the
  type's results have no heart rate readings.
  """
  def build(results, opts \\ []) do
    count = Keyword.get(opts, :count, default_count())
    type = Keyword.get(opts, :type)
    min_conf = if Keyword.get(opts, :low, false), do: 0, else: Heart.low_confidence()

    read =
      for {r, log} <- results do
        {r, Heart.readings(log, min_conf)}
      end

    with_hr = Enum.filter(read, fn {_, readings} -> readings != [] end)

    types =
      with_hr
      |> Enum.group_by(fn {r, _} -> type_key(r) end)
      |> Enum.map(fn {key, [{r, _} | _] = rs} ->
        %{key: key, label: type_label(r), count: length(rs)}
      end)
      |> Enum.sort_by(&{-&1.count, &1.label})

    type = if Enum.any?(types, &(&1.key == type)), do: type

    of_type = fn {r, _} -> type == nil or type_key(r) == type end
    without = Enum.count(read, &(of_type.(&1) and elem(&1, 1) == []))

    picked =
      with_hr
      |> Enum.filter(of_type)
      |> then(fn rs -> if count > 0, do: Enum.take(rs, count), else: rs end)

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
          test: type_label(r),
          facts: facts(r),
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
      type: type,
      without: without
    }
  end

  @doc """
  A result's test type: the course (or the treadmill) and the speeds, as the Results page
  says them.
  """
  def type_key(r), do: type_label(r)

  def type_label(r) do
    [if(r.treadmill, do: "Treadmill", else: r.course && "#{r.course} m"), r.speeds]
    |> Enum.filter(& &1)
    |> Enum.join(" · ")
  end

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
