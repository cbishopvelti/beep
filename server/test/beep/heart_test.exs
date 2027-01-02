defmodule Beep.HeartTest do
  use Beep.DataCase, async: true

  import Beep.AccountsFixtures

  alias Beep.{Heart, Results}
  alias BeepWeb.HeartChart

  @log """
  start,1781172000000,300,20
  0.0,94,2,1,0,0.0
  1.0,93,80,1,0,2.2
  2.0,0,63,1,0,4.4
  clock,3
  3.0,95,79,1,0,6.7
  4.0,400,90,1,0,8.9
  5.0,97,49,1,1,11.1
  7.0,98,95,1,1,15.6
  end,6.5,1,1,15.6,98,95
  """

  test "reads the heart rate as the phone's chart does" do
    # Above 0 and up to 300 bpm, none after the end, confidence at least the one asked for.
    assert Heart.readings(@log) == [{0.0, 94.0}, {1.0, 93.0}, {3.0, 95.0}, {5.0, 97.0}]
    assert Heart.readings(@log, 50) == [{1.0, 93.0}, {3.0, 95.0}]
    assert Heart.readings(nil) == []
    assert Heart.readings("start,1,0,20\nrubbish\n1.0,x,90\n") == []
  end

  test "leaves out the stop's own reading, which a 0.0.33 watch took at the finish" do
    # Paused at 245.1 s, finished later on the phone: 142 is the finish's heart rate.
    log = """
    start,1781172000000,0,20
    244.3,171,90,6,2,1200.0
    245.3,171,92,6,2,1203.0
    245.1,142,53,6,2,1202.0
    end,245.1,6,2,1202.0,175,150
    """

    assert Heart.readings(log) == [{244.3, 171.0}]
  end

  defp log(minutes, bpm) do
    lines = for s <- 0..(minutes * 60), do: "#{s}.0,#{bpm + div(s, 30)},90,1,0,0.0"
    Enum.join(["start,1781172000000,0,20" | lines], "\n")
  end

  defp put(user, n, opts) do
    entry = %{
      "f" => "beeptest.#{1_765_880_000 + n}.csv",
      "t" => (1_765_880_000 + n) * 1000,
      "m" => Keyword.get(opts, :m, 20),
      "p" => 0,
      "l" => 7,
      "s" => 3,
      "dur" => 400,
      "max" => 180,
      "avg" => 150
    }

    entry = Map.merge(entry, Keyword.get(opts, :entry, %{}))
    Results.put(user.id, entry, log: Keyword.get(opts, :log))
  end

  test "overlays the newest results, the newest solid and older ones fainter" do
    user = user_fixture()
    for n <- 1..6, do: put(user, n, log: log(n, 100 + n))
    put(user, 7, m: 15, log: log(3, 120))
    # One with a log but no heart rate, and one without a log.
    put(user, 8, log: "start,1,0,20\n0.0,0,0,1,0,0.0\n")
    put(user, 9, [])

    results = Results.with_logs(user.id)
    assert length(results) == 8

    chart = HeartChart.build(results)

    assert Enum.map(chart.types, & &1.label) == ["20 m", "15 m"]
    assert chart.filter == []
    assert {chart.count, chart.total, chart.without} == {5, 7, 1}

    # The five newest with heart rate, newest first in the key and drawn last, each in its
    # type's colour as there are two types.
    assert length(chart.shown) == 5
    assert [%{newest: true, opacity: "1", width: "2.5"} = newest | older] = chart.shown
    # A gentle fade: 0.15 a line while that's enough, else evenly down to 0.2.
    assert Enum.map(older, & &1.opacity) == ["0.85", "0.7", "0.55", "0.4"]
    assert Enum.map(older, & &1.width) == ["2.31", "2.13", "1.94", "1.75"]
    assert List.last(chart.lines).newest
    assert "M" <> _ = newest.d
    assert newest.test == "15 m"
    assert newest.color != hd(older).color

    # One type picked, all of them asked for: the six 20 m tests, in the heart's colour, longest
    # 6 minutes along the bottom.
    type = Enum.find(chart.types, &(&1.label == "20 m")).key
    chart = HeartChart.build(results, filter: [type], count: 50)
    assert {chart.count, chart.total, chart.without} == {6, 6, 1}
    assert chart.filter == [type]
    assert chart.shown |> Enum.map(& &1.color) |> Enum.uniq() == ["#f43f5e"]
    assert List.last(chart.shown).opacity == "0.25"
    assert Enum.map(chart.x_ticks, & &1.label) == ~w(0 1 2 3 4 5 6)
    assert hd(chart.y_ticks).label == "90"

    # A type no result has any more is dropped, and a count that isn't one is the default.
    chart = HeartChart.build(results, filter: ["9/9/9"], count: 0)
    assert {chart.filter, chart.count, chart.total} == {[], 5, 7}
  end

  test "a gap in the readings breaks the line" do
    user = user_fixture()
    put(user, 1, log: "start,1,0,20\n0.0,100,90,1,0,0\n1.0,101,90,1,0,0\n30.0,120,90,1,0,0\n")

    [line] = HeartChart.build(Results.with_logs(user.id)).shown
    assert [_, _] = String.split(line.d, "M", trim: true)
  end

  test "by level, tests of different timings line up level by level" do
    user = user_fixture()
    # Two 20 m tests on the standard speeds (level 3 has 8 shuttles): one with a minute a level,
    # one twice as quick; both stop 4 shuttles into level 3 (3.5), half a second (a quarter) after
    # their last reading. (A reading at the end's own time isn't drawn: see `Heart.readings/2`.)
    slow = Enum.map_join(0..150, "\n", &"#{&1}.0,#{100 + &1},90,#{div(&1, 60) + 1},0,0.0")
    quick = Enum.map_join(0..75, "\n", &"#{&1}.0,#{100 + &1},90,#{div(&1, 30) + 1},0,0.0")
    put(user, 1, log: "start,1,0,20\n" <> slow <> "\nend,150.5,3,4,0,250,200")
    put(user, 2, log: "start,1,0,20\n" <> quick <> "\nend,75.25,3,4,0,175,150")

    assert Heart.levels("start,1,0,20\n" <> quick <> "\nend,75,3,4,0,175,150") ==
             {[{1, 0.0}, {2, 30.0}, {3, 60.0}], {75.0, 3, 4}}

    # Alternating levels: a step back is part of the level before it.
    levels = [1, 2, 1, 3, 1, 4, 2]
    alternating = levels |> Enum.with_index(&"#{&2 * 10}.0,120,90,#{&1},0,0.0") |> Enum.join("\n")

    assert Heart.levels("start,1,0,20,a2x50:0\n" <> alternating <> "\nend,65,5,0,0,175,150") ==
             {[{1, 0.0}, {2, 10.0}, {3, 30.0}, {4, 50.0}], {65.0, 5, 0}}

    chart = HeartChart.build(Results.with_logs(user.id), by_level: true)
    assert chart.by_level and chart.x_label == "level"
    assert Enum.map(chart.x_ticks, & &1.label) == ~w(1 2 3)
    assert [_] = chart.bands

    # Where each line is at each level's start, and at its last reading: the same places across.
    xs = fn line ->
      line.d |> String.split(" ") |> Enum.chunk_every(2) |> Enum.map(fn [x | _] -> x end)
    end

    [quick_line, slow_line] = chart.shown
    quick_xs = xs.(quick_line)
    slow_xs = xs.(slow_line)
    assert Enum.at(quick_xs, 30) == Enum.at(slow_xs, 60)
    assert Enum.at(quick_xs, 60) == Enum.at(slow_xs, 120)
    assert List.last(quick_xs) == List.last(slow_xs)

    # By time they don't.
    [quick_line, slow_line] = HeartChart.build(Results.with_logs(user.id)).shown
    assert Enum.at(xs.(quick_line), 30) != Enum.at(xs.(slow_line), 60)
  end

  test "by level, an interval is its hard part and its recovery, each as long as it took" do
    user = user_fixture()
    # 60 s hard and 30 s of recovery, stopped 45 s into the third.
    log =
      Enum.map_join(0..224, "\n", fn t ->
        "#{t}.0,#{100 + rem(t, 50)},90,#{div(t, 90) + 1},#{div(rem(t, 90), 60)},0.0"
      end)

    log = "start,1,0,20,i2x60x30\n" <> log <> "\nend,225.0,3,0,0,149,120"
    put(user, 1, log: log, entry: %{"p" => "i2x60x30", "l" => 3, "s" => 0, "d" => 0})
    chart = HeartChart.build(Results.with_logs(user.id), by_level: true)
    assert Enum.map(chart.x_ticks, & &1.label) == ~w(1 2 3)
    assert [%{test: "Intervals", score: "2 intervals", d: d}] = chart.shown

    # 90 s is an interval's width all along, the last one's too.
    xs =
      for [x, _] <- d |> String.split(" ") |> Enum.chunk_every(2),
          do: x |> String.slice(1..-1//1) |> Float.parse() |> elem(0)

    wide = Enum.at(xs, 90) - Enum.at(xs, 0)
    assert_in_delta Enum.at(xs, 180) - Enum.at(xs, 90), wide, 0.1
    assert_in_delta Enum.at(xs, 224) - Enum.at(xs, 180), wide * 44 / 90, 0.1
  end

  test "by level, the warm-up before intervals is left out; by time it's there" do
    user = user_fixture()
    # 60 s of warm-up at 90 bpm, then 60 s hard at 150.
    log =
      Enum.map_join(0..119, "\n", fn t ->
        if t < 60, do: "#{t}.0,90,90,0,0,0.0", else: "#{t}.0,150,90,1,0,0.0"
      end)

    log = "start,1,0,20,i2x60x30x60\n" <> log <> "\nend,120.0,1,1,0,150,120"
    put(user, 1, log: log, entry: %{"p" => "i2x60x30x60", "l" => 1, "s" => 1, "d" => 0})
    readings = fn chart -> hd(chart.shown).d |> String.split(" ") |> length() |> div(2) end
    assert readings.(HeartChart.build(Results.with_logs(user.id), by_level: true)) == 60
    assert readings.(HeartChart.build(Results.with_logs(user.id))) == 120
  end

  test "the hard parts' average leaves out the warm-up and the recoveries" do
    user = user_fixture()
    # 60 s of warm-up at 90 bpm, 60 s hard at 150, 30 s easy at 120, 30 s hard at 180,
    # stopped there or with its recovery begun.
    log =
      Enum.map_join(0..179, "\n", fn t ->
        {bpm, at} =
          cond do
            t < 60 -> {90, "0,0"}
            t < 120 -> {150, "1,0"}
            t < 150 -> {120, "1,1"}
            true -> {180, "2,0"}
          end

        "#{t}.0,#{bpm},20,#{at},0.0"
      end)

    log = "start,1,0,20,i2x60x30x60\n" <> log <> "\nend,180.0,2,0,0,180,130"
    assert Heart.hard_average(log) == 150
    assert Heart.hard_average(log <> "\n180.0,170,20,2,1,0.0") == 160
    assert Heart.hard_average("start,1,0,20") == nil

    put(user, 1, log: log, entry: %{"p" => "i2x60x30x60", "l" => 2, "s" => 0, "d" => 0})
    put(user, 2, entry: %{"p" => "i2x60x30x60", "l" => 2, "s" => 0, "d" => 0})
    put(user, 3, log: log(10, 110))
    results = Results.list(user.id)
    id = Results.id(user.id, Enum.find(results, &(&1.kind != hd(results).kind)).f)
    averages = Results.hard_averages(user.id, results)
    assert Map.values(averages) == [150]
    refute is_map_key(averages, id)
    assert Results.hard_averages(user_fixture().id, results) == %{}
  end

  test "the zones that begin within the chart, from the maximum heart rate" do
    # As the phone has it: each zone's first whole heart rate is the first that rounds into it.
    assert Enum.map(Heart.zones(190), fn {zone, bpm} -> {zone, ceil(bpm)} end) ==
             [{1, 95}, {2, 114}, {3, 133}, {4, 152}, {5, 171}]

    assert Heart.zones(nil) == []

    user = user_fixture()
    # 110 to 130 bpm: a chart from 100 to 140.
    put(user, 1, log: log(10, 110))
    results = Results.with_logs(user.id)

    plain = HeartChart.build(results)
    assert plain.zones == []
    assert Enum.map(plain.y_ticks, & &1.label) == ~w(100 110 120 130 140)

    chart = HeartChart.build(results, max_hr: 190)
    assert [%{zone: 2, bpm: "114", name: "Z2"}, %{zone: 3, bpm: "133", name: "Z3"}] = chart.zones
    # Up the side, highest zone highest, and room for the names beside the lines.
    assert [z2, z3] = Enum.map(chart.zones, &String.to_float(&1.y))
    assert z3 < z2
    assert chart.plot.w < plain.plot.w
  end

  test "beside the zones' numbers, only the round ones past them" do
    user = user_fixture()
    # 86 to 196 bpm, so a number every 20, and all five zones (95 to 171) begin among them.
    put(user, 1, log: log(55, 86))
    chart = HeartChart.build(Results.with_logs(user.id), max_hr: 190)
    assert length(chart.zones) == 5
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(80 180 200)
  end
end
