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
    assert Enum.map(older, & &1.opacity) == ["0.6", "0.44", "0.28", "0.12"]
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
end
