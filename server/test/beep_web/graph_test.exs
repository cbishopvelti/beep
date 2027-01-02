defmodule BeepWeb.GraphTest do
  use ExUnit.Case, async: true

  alias Beep.Results.TestType
  alias BeepWeb.Graph

  @day 86_400
  @now 1_766_000_000

  defp result(id, days_ago, level, entry \\ %{"m" => 20, "p" => 0}) do
    kind = TestType.of(entry)

    %{
      id: id,
      at: DateTime.from_unix!(@now - days_ago * @day),
      score: "#{level}.0",
      kind: kind,
      type: TestType.key(kind),
      level: level * 1.0
    }
  end

  defp results do
    [
      result("a", 200, 7),
      result("b", 40, 8),
      result("c", 10, 9),
      result("d", 2, 6, %{"m" => 15, "p" => 3})
    ]
  end

  defp ids(chart), do: Enum.map(chart.dots, & &1.ids)

  test "every result, oldest first, from the first to the last, up whole levels" do
    chart = Graph.build(results(), [], nil)
    assert chart.count == 4
    assert ids(chart) == [["a"], ["b"], ["c"], ["d"]]
    # The first at the left, the last at the right.
    assert hd(chart.dots).x == chart.plot.left
    assert List.last(chart.dots).x == chart.plot.right
    # Half a level of room: 5 to 10.
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(5 6 7 8 9 10)
    assert hd(chart.y_ticks).y == chart.plot.bottom
    assert chart.x_ticks != []
    assert List.last(chart.dots).color == "#1b7f2a"
  end

  test "the filter and the dates" do
    chart = Graph.build(results(), ["15/3/0"], nil)
    assert ids(chart) == [["d"]]

    window = Graph.window("month", nil, nil, @now)
    assert window == {@now - 31 * @day, @now}
    chart = Graph.build(results(), [], window)
    assert ids(chart) == [["c"], ["d"]]

    assert Graph.window("all", nil, nil, @now) == nil
    chart = Graph.build(results(), ["15/0/0"], window)
    assert chart.count == 0
  end

  test "results over one another are one dot, a slice each, with a line between the same type's" do
    police = %{"m" => 15, "p" => 3}
    far = result("a", 200, 7)

    # Apart: each its own dot, not split.
    chart = Graph.build([far, result("b", 10, 9), result("c", 2, 6)], [], nil)
    assert Enum.all?(chart.dots, &(&1.slices == [] and &1.lines == [] and &1.r == 6))

    # The same type: one colour, and a line from edge to edge.
    chart = Graph.build([far, result("b", 2, 9), result("c", 2, 9)], [], nil)
    assert chart.count == 3
    assert [_, %{ids: ["b", "c"], r: 7.5} = dot] = chart.dots
    assert Enum.map(dot.slices, & &1.color) == ["#2f6fed", "#2f6fed"]
    assert dot.lines == [%{x: dot.x, y: dot.y + 7.5}, %{x: dot.x, y: dot.y - 7.5}]
    assert dot.title =~ ~r/^9.0 · .* · 20 m\n9.0 · .* · 20 m$/

    # Two types: each its colour, and no line.
    chart = Graph.build([far, result("b", 2, 9, police), result("c", 2, 9)], [], nil)
    assert [_, %{ids: ["c", "b"], lines: []} = dot] = chart.dots
    assert Enum.map(dot.slices, & &1.color) == ["#2f6fed", "#1b7f2a"]

    # Two of one and one of another: a line between the two alone.
    chart =
      Graph.build(
        [far] ++
          for(
            {id, e} <- [{"b", %{}}, {"c", police}, {"d", %{}}],
            do: result(id, 2, 9, Map.merge(%{"m" => 20, "p" => 0}, e))
          ),
        [],
        nil
      )

    assert [_, %{ids: ["b", "d", "c"], lines: [_], r: 9.0}] = chart.dots

    # The filter takes a type's slices out, and leaves the colours alone.
    chart = Graph.build([far, result("b", 2, 9, police), result("c", 2, 9)], ["15/3/0"], nil)
    assert [%{ids: ["b"], slices: [], color: "#1b7f2a"}] = chart.dots
  end

  test "by a heart rate: every type that has one, interval training too, up in tens of bpm" do
    session = %{"m" => 20, "p" => "i4x240x180x600"}

    results = [
      Map.merge(result("a", 20, 7), %{avg: 168, max: 190}),
      Map.merge(result("b", 10, 4, session), %{avg: 151, max: 184}),
      # None read.
      Map.merge(result("c", 2, 8), %{avg: nil, max: nil})
    ]

    at = fn metric, hard ->
      for r <- Graph.by(results, metric, hard), do: {r.id, r.value}
    end

    assert at.("level", %{}) == [{"a", 7.0}, {"c", 8.0}]
    assert at.("average", %{}) == [{"a", 168}, {"b", 151}]
    assert at.("max", %{}) == [{"a", 190}, {"b", 184}]
    # A beep test's hard part is all of it; a session whose log isn't here has none.
    assert at.("hard", %{"b" => 171}) == [{"a", 168}, {"b", 171}]
    assert at.("hard", %{}) == [{"a", 168}]

    chart = Graph.build(results, [], nil, metric: "average")
    assert ids(chart) == [["a"], ["b"]]
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(140 150 160 170 180)
    assert List.last(chart.dots).color == "#5cdb14"
    assert List.last(chart.dots).title =~ ~r/^151 bpm · .* · Intervals$/
    assert Graph.build([], [], nil, metric: "max").count == 0
    assert chart.zones == []

    # With a maximum, the zones that begin on it: 151 is in zone 3 (from 133), so it goes down to
    # that one's start. Round numbers are kept clear of theirs.
    chart = Graph.build(results, [], nil, metric: "average", max_hr: 190)

    assert Enum.map(chart.zones, &{&1.name, &1.bpm}) == [
             {"Z3", "133"},
             {"Z4", "152"},
             {"Z5", "171"}
           ]

    assert Enum.map(chart.y_ticks, & &1.label) == ~w(140 160 180)
    assert chart.plot.right < chart.width - 14
    assert Enum.all?(chart.zones, &(&1.y > chart.plot.top and &1.y < chart.plot.bottom))
    assert Graph.build(results, [], nil, max_hr: 190).zones == []
  end

  test "by levels completed and by time, interval training too" do
    session = %{"m" => 20, "p" => "i4x240x180x600"}

    results = [
      Map.merge(result("a", 20, 7), %{completed: 6, duration: 450}),
      Map.merge(result("b", 10, 4, session), %{completed: 4, duration: 2280}),
      Map.merge(result("c", 2, 8), %{completed: 7, duration: nil})
    ]

    chart = Graph.build(results, [], nil, metric: "levels", max_hr: 190)
    assert ids(chart) == [["a"], ["b"], ["c"]]
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(3 4 5 6 7 8)
    assert chart.zones == []
    assert hd(chart.dots).title =~ ~r/^6 levels completed · 7.0 · .* · 20 m$/

    chart = Graph.build(results, [], nil, metric: "time", max_hr: 190)
    assert ids(chart) == [["a"], ["b"]]
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(5 10 15 20 25 30 35 40)
    assert List.last(chart.dots).title =~ ~r/^38:00 · .* · Intervals$/
    assert Graph.build(results, ["20/0/0"], nil, metric: "time").count == 1
  end

  test "From and To are whole days, either way round, either left open" do
    {a, b} = Graph.window("custom", "2025-12-01", "2025-12-03", @now)
    assert b - a == 3 * @day - 1
    assert Graph.window("custom", "2025-12-03", "2025-12-01", @now) == {a, b}
    assert {^a, @now} = Graph.window("custom", "2025-12-01", nil, @now)
    assert {0, ^b} = Graph.window("custom", nil, "2025-12-03", @now)
    assert Graph.window("custom", nil, nil, @now) == nil

    # Left open at the start, it goes from the first result.
    chart = Graph.build(results(), [], Graph.window("custom", nil, nil, @now))
    assert chart.count == 4
    chart = Graph.build(results(), [], {0, @now - 30 * @day})
    assert ids(chart) == [["a"], ["b"]]
    assert hd(chart.dots).x == chart.plot.left
  end
end
