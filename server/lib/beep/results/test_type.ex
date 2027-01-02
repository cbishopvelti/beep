defmodule Beep.Results.TestType do
  @moduledoc """
  A result's test type, as the phone's Results filter has it (`store::Kind`,
  android/src/ui/results.rs): its course, speed progression and treadmill setting (the treadmill's
  options or fixed incline, `link::tm_kind`, not the body weight). A result is compared only with
  its own type's, and each type has the chip, colour and name the phone gives it, so the website's
  filter and graph look like the phone's.

  Also where a score is in levels (`level_position/4`, `tables::level_position`): what the graph
  plots up its side, so results on any course and speeds share one axis.

  The numbers here are the phone's (android/src/tables.rs, android/src/link.rs,
  android/src/ui/chart.rs); a change there goes here too.
  """

  # The treadmill setting's bits (link.rs).
  @tm_on 1
  @tm_brake 2
  @tm_air 4
  @tm_fixed 8
  @tm_kg 2048
  @tm_brakes 1_048_576

  # The police test, on the recording's times and on the College's printed ones.
  @police 3
  @police_doc 5
  # How many presets there are (`PRESETS`).
  @presets 6
  # Presets by index: the first two levels' speeds, 0.5 more a level after (`PROGRESSIONS`).
  @pairs %{0 => {8.0, 9.0}, 1 => {8.0, 8.5}, 2 => {8.5, 9.5}, 4 => {8.5, 9.0}}
  # The order the phone shows the presets in (`SHOWN`).
  @shown [0, 1, 4, 2, @police, @police_doc]

  # Interval training's one type (`store::INTERVALS`), and its colour here: none of the palette's,
  # as it has no dots on the graph.
  @intervals {20, {:intervals, 4, 240, 180, 0}, 0}
  @intervals_color "#5cdb14"

  @shuttles_20 [7, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16, 16]
  @shuttles_15 [9, 10, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21]
  @police_shuttles [7, 8, 8, 8, 9, 9, 10, 10, 10, 11, 11, 12, 12, 13, 13, 13, 14]

  @doc """
  A result's type, from the entry the phone synced (its `m`, `p` and `tm`): `{m, prog, tm}`, where
  `prog` is `{:preset, i}`, `{:custom, start, inc}` or `{:table, text, [{speed, shuttles}]}`, or
  `{:alternating, prog, back, percent}` on one of those. Interval training is one type, however many
  and however long (`store::INTERVALS`): it has no score, so nothing to compare.
  """
  def of(entry) when is_map(entry) do
    case prog(entry["p"]) do
      {:intervals, _, _, _, _} -> @intervals
      p -> {course_of(entry["m"]), p, tm_kind(entry["tm"])}
    end
  end

  @doc "Whether the type is interval training: no score, so no best, and not on the graph."
  def intervals?(kind), do: kind == @intervals

  @doc "Whether `key` (`key/1`) is interval training's."
  def intervals_key?(key), do: key == key(@intervals)

  defp course_of(m) when is_integer(m), do: m
  defp course_of(m) when is_float(m), do: trunc(m)
  defp course_of(_), do: 20

  @doc "A progression from the phone's JSON of it (`Prog::from_json`); the standard one if it isn't one."
  def prog(p) when is_integer(p) and p >= 0 and p < @presets, do: {:preset, p}
  def prog(p) when is_float(p) and p == trunc(p) * 1.0, do: prog(trunc(p))

  def prog([start, inc]) when is_number(start) and is_number(inc),
    do: {:custom, round2(start), round2(inc) + 0.0}

  def prog("t" <> rest = text) do
    levels =
      rest
      |> String.split(";")
      |> Enum.map(fn level ->
        [v, n] = String.split(level, "x")
        {parse_float(v), parse_int(n)}
      end)

    {:table, text, levels}
  rescue
    _ -> {:preset, 0}
  end

  # Alternating levels (`tables::Alt`): "a2x50:0", 2 levels back for 50% of one, on the speeds after
  # the colon as the phone writes them in text.
  def prog("a" <> rest) do
    [alt, base] = String.split(rest, ":", parts: 2)
    [back, pct] = String.split(alt, "x")
    {:alternating, prog_of_text(base), parse_int(back), parse_int(pct)}
  rescue
    _ -> {:preset, 0}
  end

  # Interval training (`tables::Intervals`): "i4x240x180", 4 hard parts of 240 s with 180 s of
  # recovery after each, or "i4x240x180x600" with a warm-up of 600 s before them. No speeds.
  def prog("i" <> rest) do
    case rest |> String.split("x") |> Enum.map(&parse_int/1) do
      [sets, work, rest] -> {:intervals, sets, work, rest, 0}
      [sets, work, rest, warm] -> {:intervals, sets, work, rest, warm}
    end
  rescue
    _ -> {:preset, 0}
  end

  def prog(_), do: {:preset, 0}

  # The speeds in their text form (`Prog::text`): "0", "8.5+0.25", "t8.5x7;9x8".
  defp prog_of_text("t" <> _ = text), do: prog(text)

  defp prog_of_text(text) do
    case String.split(text, "+") do
      [start, inc] -> prog([parse_float(start), parse_float(inc)])
      [i] -> prog(parse_int(i))
    end
  end

  defp round2(n), do: Float.floor(n * 100.0 + 0.5) / 100.0

  defp parse_float(text) do
    {v, ""} = Float.parse(text)
    v
  end

  defp parse_int(text) do
    {n, ""} = Integer.parse(text)
    n
  end

  @doc "The treadmill setting `tm` as a test type has it (`link::tm_kind`): 0 between two lines."
  def tm_kind(tm) when is_integer(tm) and tm > 0 do
    own = rem(tm, @tm_kg)

    cond do
      Bitwise.band(own, @tm_on) == 0 -> 0
      fixed(own) != nil -> Bitwise.band(own, Bitwise.bnot(@tm_brake + @tm_air))
      Bitwise.band(own, @tm_brake) == 0 -> own
      true -> Bitwise.bor(own, tm - rem(tm, @tm_brakes))
    end
  end

  def tm_kind(_), do: 0

  # A fixed incline, tenths of a percent, or nil for each level's own (`link::tm_fixed`).
  defp fixed(tm) do
    case div(rem(tm, @tm_kg), @tm_fixed) do
      0 -> nil
      n -> n - 1
    end
  end

  defp brake_pct(tm) do
    cond do
      Bitwise.band(tm, @tm_brake) == 0 -> 0
      div(tm, @tm_brakes) == 0 -> 100
      true -> div(tm, @tm_brakes) * 5
    end
  end

  @doc """
  The type as text, to key it by (on the page, in the filter): `"20/0/0"`, the course, the
  progression as the phone writes it (`Prog::text`: `"0"`, `"8.5+0.25"`, `"t8.5x7;9x8"`,
  `"a2x50:0"`, `"i4x240x180"`) and the treadmill setting.
  """
  def key({m, p, tm}), do: "#{m}/#{prog_text(p)}/#{tm}"

  defp prog_text({:preset, i}), do: Integer.to_string(i)
  defp prog_text({:custom, start, inc}), do: "#{js_number(start)}+#{js_number(inc)}"
  defp prog_text({:table, text, _}), do: text
  defp prog_text({:intervals, sets, work, rest, 0}), do: "i#{sets}x#{work}x#{rest}"

  defp prog_text({:intervals, sets, work, rest, warm}),
    do: "i#{sets}x#{work}x#{rest}x#{warm}"

  defp prog_text({:alternating, p, back, pct}), do: "a#{back}x#{pct}:#{prog_text(p)}"

  # A number as JavaScript writes it: 8, 8.5, 8.25.
  defp js_number(v) when v == trunc(v), do: Integer.to_string(trunc(v))
  defp js_number(v), do: :erlang.float_to_binary(v * 1.0, [:short])

  @doc """
  What the filter's chip calls the type (`results::type_label`): "20 m"; on other speeds, as the
  watch's Speeds menu says them after the course, "20 m · 8.5, 9.5", "20 m · 8.5 +0.25" or
  "20 m · Table"; the police test, "UK police", or "UK police (printed)"
  on the printed times; then alternating levels, "20 m · Alternating" (2 back, 100%) or "20 m ·
  Alternating (3 back, 40%)"; then on a treadmill "20 m · Treadmill", "20 m ·
  Treadmill (air)", "20 m · Treadmill 2.0%". Interval training is "Intervals".
  """
  def label({_, {:intervals, _, _, _, _}, _}), do: "Intervals"

  def label({m, p, tm}) do
    case treadmill_short(tm) do
      nil -> course_label(m, p)
      t -> "#{course_label(m, p)} · #{t}"
    end
  end

  defp course_label(m, {:alternating, p, 2, 100}), do: course_label(m, p) <> " · Alternating"

  defp course_label(m, {:alternating, p, back, pct}),
    do: course_label(m, p) <> " · Alternating (#{back} back, #{pct}%)"

  defp course_label(_m, {:preset, @police}), do: "UK police"
  defp course_label(_m, {:preset, @police_doc}), do: "UK police (printed)"
  defp course_label(m, {:preset, 0}), do: "#{m} m"
  defp course_label(m, p), do: "#{m} m · #{short(p)}"

  defp short({:preset, i}) do
    {a, b} = Map.get(@pairs, i, {8.0, 9.0})
    "#{js_number(a)}, #{js_number(b)}"
  end

  defp short({:custom, start, inc}), do: "#{js_number(start)} +#{js_number(inc)}"
  defp short({:table, _, _}), do: "Table"

  defp treadmill_short(tm) do
    cond do
      Bitwise.band(tm, @tm_on) == 0 ->
        nil

      fixed(tm) != nil or brake_pct(tm) not in [0, 100] ->
        treadmill_label(tm)

      true ->
        case {Bitwise.band(tm, @tm_brake) != 0, Bitwise.band(tm, @tm_air) != 0} do
          {true, true} -> "Treadmill"
          {true, false} -> "Treadmill (braking)"
          {false, true} -> "Treadmill (air)"
          {false, false} -> "Treadmill (turns only)"
        end
    end
  end

  @doc """
  What the treadmill setting `tm` is called in full (`results::treadmill_label`): "Treadmill
  (braking, air)", "Treadmill 2.0%"; nil for a test run between two lines.
  """
  def treadmill_label(tm) do
    cond do
      Bitwise.band(tm, @tm_on) == 0 ->
        nil

      fixed(tm) != nil ->
        "Treadmill #{:erlang.float_to_binary(fixed(tm) / 10, decimals: 1)}%"

      true ->
        options =
          [
            case brake_pct(tm) do
              0 -> nil
              100 -> "braking"
              p -> "braking #{p}%"
            end,
            Bitwise.band(tm, @tm_air) != 0 && "air"
          ]
          |> Enum.filter(& &1)

        if options == [], do: "Treadmill", else: "Treadmill (#{Enum.join(options, ", ")})"
    end
  end

  # The types' colours (`chart::PALETTE`): blue, orange, green, magenta, turquoise, purple, red,
  # gold, pink and brown, chosen to be told apart as small dots, the first ones the furthest apart.
  @palette ~w(#2f6fed #f07a1a #1b7f2a #d21fa4 #12c4b0 #7429b0 #c4161c #dcb400 #f58ac6 #6b4a1e)
  # The palette's first three are kept for these, while the others last.
  @own_colors %{
    {20, {:preset, 0}, 0} => 0,
    {15, {:preset, 0}, 0} => 1,
    {15, {:preset, @police}, 0} => 2
  }

  @doc """
  Each type's colour (`chart::kind_colors`), `%{type => "#rrggbb"}`, for `types` in the order they
  were first run: 20 m blue, 15 m orange and the police test green, and every other type the first
  colour no type before it has, so no two are alike until there are more than ten (then the
  colours go round again). Give it every type the account has, not only the ones on show: a type
  then keeps its colour whatever the filter, and a new one doesn't change the others'. Interval
  training's is a lime green of its own, so it takes none of theirs.
  """
  def colors(types) do
    {intervals, types} = types |> Enum.uniq() |> Enum.split_with(&intervals?/1)

    types
    |> Enum.reduce({%{}, %{}}, fn type, {colors, used} ->
      i = slot(@own_colors[type], used)
      {Map.put(colors, type, Enum.at(@palette, i)), Map.update(used, i, 1, &(&1 + 1))}
    end)
    |> elem(0)
    |> Map.merge(Map.new(intervals, &{&1, @intervals_color}))
  end

  # The type's own colour if nothing has it, or the least used, those nobody owns first.
  defp slot(own, used) when own != nil and not is_map_key(used, own), do: own

  defp slot(_own, used) do
    n = map_size(@own_colors)
    free = Enum.to_list(n..(length(@palette) - 1)) ++ Enum.to_list(0..(n - 1))
    Enum.min_by(free, &Map.get(used, &1, 0))
  end

  @doc """
  The order the phone lists types in (`chart::progress_series`): 20 m, then 15 m, then other
  courses by length; the presets in the order they're shown, then custom speeds, then tables,
  then alternating levels by their speeds; between two lines before a treadmill. Interval training
  comes last.
  """
  def sort_key({m, {:intervals, _, _, _, _} = p, tm}), do: {3, m, prog_order(p), tm}

  def sort_key({m, p, tm}) do
    rank =
      case m do
        20 -> 0
        15 -> 1
        _ -> 2
      end

    {rank, m, prog_order(p), tm}
  end

  defp prog_order({:preset, i}), do: {0, Enum.find_index(@shown, &(&1 == i)) || 99, i}
  defp prog_order({:custom, start, inc}), do: {1, start, inc}
  defp prog_order({:table, _, levels}), do: {2, levels, 0}
  defp prog_order({:alternating, p, back, pct}), do: {3, prog_order(p), {back, pct}}
  defp prog_order({:intervals, sets, work, rest, warm}), do: {4, sets, {work, rest, warm}}

  @doc """
  Where a score of `level.shuttle` is in levels on an `m` metre course in progression `p`
  (`tables::level_position`): `level` plus the share of that level's shuttles run, so 7.5 of 10 is
  7.5 and a level run to its end, 8.11 of 11, is 9. A level the table hasn't got counts whole.
  """
  def level_position(m, level, shuttle, p) do
    n = if level >= 1, do: Enum.at(shuttles(m, p), level - 1, 0), else: 0
    share = if n > 0, do: min(shuttle, n) / n, else: 0.0
    level + share
  end

  @doc """
  The shuttles in each level, level 1 first (`tables::shuttles`); alternating levels have their
  speeds' (a step back runs fewer, and scores nothing). An interval has two: its hard part and its
  recovery.
  """
  def shuttles(_m, {:intervals, _, work, rest, warm}),
    do: List.duplicate(2, min(99, div(3 * 3600 - warm, work + rest)))

  def shuttles(m, {:alternating, p, _, _}), do: shuttles(m, p)
  def shuttles(_m, {:preset, i}) when i in [@police, @police_doc], do: @police_shuttles
  def shuttles(_m, {:table, _, levels}), do: Enum.map(levels, &elem(&1, 1))

  def shuttles(m, p) do
    m = if m in 5..100, do: m, else: 20

    case {m, p} do
      {20, {:preset, 0}} -> @shuttles_20
      {15, {:preset, 0}} -> @shuttles_15
      _ -> for l <- 1..21, do: trunc(Float.floor(60.0 / (m * 1.0 * 3.6 / speed(l, p)))) + 1
    end
  end

  @doc """
  The score of a test of `distance` metres, as the phone writes it (`tables::Point::text`): "9.4".
  With alternating levels the next level's 0 is reached once the step back before it is run: level
  5 run to its end is "5.9", then "5.9+1" a shuttle into the step back, and "6.0" at the end of it.
  Interval training says how many hard parts were run to their end, "4 intervals".
  """
  def score_text(m, l, s, {:intervals, _, _, _, _} = p, distance) do
    case completed(m, l, s, p, distance) do
      1 -> "1 interval"
      n -> "#{n} intervals"
    end
  end

  def score_text(m, l, 0, {:alternating, p, _, _} = alt, distance) do
    case in_step_back(m, l, alt, distance) do
      nil -> "#{l}.0"
      run -> "#{l - 1}.#{Enum.at(shuttles(m, p), l - 2)}" <> if(run > 0, do: "+#{run}", else: "")
    end
  end

  def score_text(_m, l, s, _p, _distance), do: "#{l}.#{s}"

  # The shuttles run of the step back before level `l` by a test that scored `l.0` and stopped in
  # it, by its distance; nil when it ran all of it, or there's none.
  defp in_step_back(m, l, {:alternating, p, back, pct}, distance)
       when is_integer(m) and m > 0 and is_integer(distance) and l > 2 do
    n = shuttles(m, p)
    part = fn level -> back_shuttles(n, level, back, pct) end

    if l <= length(n) do
      before = Enum.sum(Enum.take(n, l - 1)) + Enum.sum(for i <- 2..(l - 2)//1, do: part.(i))
      run = div(distance, m) - before
      if run < part.(l - 1), do: run
    end
  end

  defp in_step_back(_m, _l, _p, _distance), do: nil

  @doc """
  How many levels a test that scored `l.s` ran to their end (the phone's `Entry::levels_done`), each
  step back of alternating levels one too (`distance` says whether it stopped in one); in interval
  training, how many hard parts.
  """
  def completed(_m, l, s, {:intervals, _, _, _, _}, _distance),
    do: max(l - 1, 0) + if(l > 0 and s > 0, do: 1, else: 0)

  def completed(m, l, s, p, distance) do
    n = shuttles(m, p)
    whole = if l >= 1 and s > 0 and s >= Enum.at(n, l - 1, s + 1), do: 1, else: 0
    min(max(l - 1, 0), length(n)) + whole + step_backs(m, l, s, p, length(n), distance)
  end

  # The steps back run to their end: one after each level from 2 to the last but one.
  defp step_backs(m, l, s, {:alternating, _, _, _} = p, last, distance) do
    stopped = s == 0 and in_step_back(m, l, p, distance) != nil
    max(min(l - 1, last - 1) - 1 - if(stopped, do: 1, else: 0), 0)
  end

  defp step_backs(_m, _l, _s, _p, _last, _distance), do: 0

  # The step back after `level` (`tables::Alt::shuttles`): to the nearest shuttle, a half up.
  defp back_shuttles(n, level, back, pct),
    do: max(div(Enum.at(n, max(level - back, 1) - 1) * pct + 50, 100), 1)

  defp speed(1, {:preset, i}), do: elem(Map.get(@pairs, i, {8.0, 9.0}), 0)
  defp speed(l, {:preset, i}), do: elem(Map.get(@pairs, i, {8.0, 9.0}), 1) + 0.5 * (l - 2)
  defp speed(l, {:custom, start, inc}), do: start + inc * (l - 1)
end
