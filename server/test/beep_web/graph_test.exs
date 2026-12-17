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

  test "every result, oldest first, from the first to the last, up whole levels" do
    chart = Graph.build(results(), [], nil)
    assert chart.count == 4
    assert Enum.map(chart.dots, & &1.id) == ~w(a b c d)
    # The first at the left, the last at the right.
    assert hd(chart.dots).x == chart.plot.left
    assert List.last(chart.dots).x == chart.plot.right
    # Half a level of room: 5 to 10.
    assert Enum.map(chart.y_ticks, & &1.label) == ~w(5 6 7 8 9 10)
    assert hd(chart.y_ticks).y == chart.plot.bottom
    assert chart.x_ticks != []
    assert List.last(chart.dots).color == "#2b4fb8"
  end

  test "the filter and the dates" do
    chart = Graph.build(results(), ["15/3/0"], nil)
    assert Enum.map(chart.dots, & &1.id) == ["d"]

    window = Graph.window("month", nil, nil, @now)
    assert window == {@now - 31 * @day, @now}
    chart = Graph.build(results(), [], window)
    assert Enum.map(chart.dots, & &1.id) == ~w(c d)

    assert Graph.window("all", nil, nil, @now) == nil
    chart = Graph.build(results(), ["15/0/0"], window)
    assert chart.count == 0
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
    assert Enum.map(chart.dots, & &1.id) == ~w(a b)
    assert hd(chart.dots).x == chart.plot.left
  end
end
