defmodule Beep.Results.TestTypeTest do
  use ExUnit.Case, async: true

  alias Beep.Results.TestType

  defp type(entry), do: TestType.of(entry)

  test "a type is the course, the speeds and the treadmill's options, not the body weight" do
    assert type(%{"m" => 20, "p" => 0}) == {20, {:preset, 0}, 0}
    assert type(%{"m" => 20}) == type(%{"m" => 20, "p" => 0})
    assert type(%{"m" => 25, "p" => [8.5, 0.25]}) == {25, {:custom, 8.5, 0.25}, 0}
    # Braking and air (6) on, with two body weights: one type.
    assert type(%{"m" => 20, "p" => 0, "tm" => 7 + 2048 * 80}) ==
             type(%{"m" => 20, "p" => 0, "tm" => 7 + 2048 * 90})

    # A treadmill setting turned off is between two lines.
    assert type(%{"m" => 20, "p" => 0, "tm" => 6}) == type(%{"m" => 20, "p" => 0})
  end

  test "keys" do
    assert TestType.key({20, {:preset, 0}, 0}) == "20/0/0"
    assert TestType.key(type(%{"m" => 25, "p" => [8.5, 0.25]})) == "25/8.5+0.25/0"
    assert TestType.key(type(%{"m" => 20, "p" => [8, 1]})) == "20/8+1/0"
    assert TestType.key(type(%{"m" => 20, "p" => "t8.5x7;9x8"})) == "20/t8.5x7;9x8/0"
  end

  test "chip labels say what the phone's do" do
    label = &TestType.label(type(&1))

    assert label.(%{"m" => 20, "p" => 0}) == "20 m"
    assert label.(%{"m" => 15, "p" => 0}) == "15 m"
    assert label.(%{"m" => 20, "p" => 2}) == "20 m · 8.5, 9.5"
    assert label.(%{"m" => 20, "p" => 1}) == "20 m · 8, 8.5"
    assert label.(%{"m" => 15, "p" => 3}) == "UK police"
    assert label.(%{"m" => 15, "p" => 5}) == "UK police (printed)"
    assert label.(%{"m" => 25, "p" => [8.5, 0.25]}) == "25 m · 8.5 +0.25"
    assert label.(%{"m" => 20, "p" => "t8.5x7;9x8"}) == "20 m · Table"
    assert label.(%{"m" => 20, "p" => 0, "tm" => 7}) == "20 m · Treadmill"
    assert label.(%{"m" => 20, "p" => 0, "tm" => 5}) == "20 m · Treadmill (air)"
    assert label.(%{"m" => 20, "p" => 0, "tm" => 1}) == "20 m · Treadmill (turns only)"
    # A fixed 2.0%: 1 + 20 tenths.
    assert label.(%{"m" => 20, "p" => 0, "tm" => 1 + 8 * 21}) == "20 m · Treadmill 2.0%"
    # Half the braking.
    assert label.(%{"m" => 20, "p" => 0, "tm" => 7 + 10 * 1_048_576}) ==
             "20 m · Treadmill (braking 50%, air)"
  end

  test "alternating levels are a type of their own, on any speeds" do
    alt = type(%{"m" => 20, "p" => "a2x50:0"})
    assert alt == {20, {:alternating, {:preset, 0}, 2, 50}, 0}
    refute alt == type(%{"m" => 20, "p" => 0})
    assert TestType.key(alt) == "20/a2x50:0/0"
    assert TestType.label(alt) == "20 m · Alternating (2 back, 50%)"
    assert TestType.shuttles(20, elem(alt, 1)) == TestType.shuttles(20, {:preset, 0})
    # (20 + 0 + 2 + 50/5) % 4, as the phone's.

    for {p, label} <- [
          {"a3x40:8.5+0.25", "20 m · 8.5 +0.25 · Alternating (3 back, 40%)"},
          {"a2x100:3", "UK police · Alternating"},
          {"a2x200:0", "20 m · Alternating (2 back, 200%)"},
          {"a1x100:t8.5x7;9x8", "20 m · Table · Alternating (1 back, 100%)"}
        ] do
      t = type(%{"m" => 20, "p" => p})
      assert TestType.key(t) == "20/#{p}/0"
      assert TestType.label(t) == label
    end

    assert TestType.label(type(%{"m" => 20, "p" => "a2x100:0", "tm" => 7})) ==
             "20 m · Alternating · Treadmill"

    # After the types that don't, by their speeds.
    order =
      ["a2x50:1", "t8.5x7", "a2x50:0", 1, 0]
      |> Enum.map(&type(%{"m" => 20, "p" => &1}))
      |> Enum.sort_by(&TestType.sort_key/1)
      |> Enum.map(&TestType.key/1)

    assert order == ["20/0/0", "20/1/0", "20/t8.5x7/0", "20/a2x50:0/0", "20/a2x50:1/0"]
    # What isn't one is the standard test, as any progression that isn't.
    assert TestType.prog("a2x:0") == {:preset, 0}
  end

  # The same types and colours as the phone's (`chart.rs`, `each_type_has_its_own_colour`).
  test "interval training is one type, however many and however long, and the last listed" do
    intervals = type(%{"m" => 20, "p" => "i4x240x180"})
    assert intervals == type(%{"m" => 15, "p" => "i3x480x120", "tm" => 7})
    assert TestType.intervals?(intervals) and not TestType.intervals?(type(%{"p" => 0}))
    assert TestType.key(intervals) == "20/i4x240x180/0"
    assert TestType.label(intervals) == "Intervals"
    assert TestType.prog("i3x480x120") == {:intervals, 3, 480, 120, 0}
    assert TestType.prog("i3x480x120x600") == {:intervals, 3, 480, 120, 600}
    assert TestType.of(%{"m" => 20, "p" => "i3x480x120x600"}) == TestType.of(%{"p" => "i1x30x30"})
    assert TestType.prog("i3x") == {:preset, 0}

    other = type(%{"m" => 30, "p" => "a2x50:0", "tm" => 7})
    assert Enum.sort_by([intervals, other], &TestType.sort_key/1) == [other, intervals]

    # Its colour takes none of the others'.
    assert TestType.colors([intervals, other]) ==
             Map.put(TestType.colors([other]), intervals, "#5cdb14")

    # The hard parts run to their end are what it did.
    assert TestType.completed(20, 0, 0, {:intervals, 4, 240, 180, 600}, 0) == 0
    assert TestType.completed(20, 5, 1, {:intervals, 4, 240, 180, 600}, 0) == 5
    assert TestType.completed(20, 5, 0, {:intervals, 4, 240, 180, 600}, 0) == 4

    score = fn l, s -> TestType.score_text(20, l, s, {:intervals, 4, 240, 180, 600}, 0) end

    assert for({l, s} <- [{0, 0}, {1, 0}, {1, 1}, {2, 0}, {5, 0}, {5, 1}], do: score.(l, s)) ==
             [
               "0 intervals",
               "0 intervals",
               "1 interval",
               "1 interval",
               "4 intervals",
               "5 intervals"
             ]
  end

  test "each type has its own colour, whatever comes after it" do
    standard = type(%{"m" => 20, "p" => 0})
    course_15 = type(%{"m" => 15, "p" => 0})
    police = type(%{"m" => 15, "p" => 3})
    printed = type(%{"m" => 15, "p" => 5})
    treadmill = type(%{"m" => 20, "p" => 0, "tm" => 7})
    alternating = type(%{"m" => 20, "p" => "a2x50:0"})

    types = [treadmill, police, standard, printed, treadmill, alternating, course_15]
    colors = TestType.colors(types)

    assert colors == %{
             standard => "#2f6fed",
             course_15 => "#f07a1a",
             police => "#1b7f2a",
             treadmill => "#d21fa4",
             printed => "#12c4b0",
             alternating => "#7429b0"
           }

    # A type run later leaves the others as they were.
    assert Map.take(TestType.colors(types ++ [type(%{"m" => 25, "p" => 0})]), types) == colors

    # Ten types, ten colours; then they go round again, the first three last.
    other = for m <- 30..41, do: type(%{"m" => m, "p" => 0})
    ten = other |> Enum.take(10) |> TestType.colors() |> Map.values()
    assert length(Enum.uniq(ten)) == 10
    twelve = TestType.colors(other)
    assert twelve[Enum.at(other, 10)] == "#d21fa4"
  end

  test "types sort as the phone lists them: 20 m, 15 m, then other courses; presets as shown" do
    types =
      [
        %{"m" => 25, "p" => 0},
        %{"m" => 15, "p" => 5},
        %{"m" => 15, "p" => 3},
        %{"m" => 20, "p" => 0, "tm" => 7},
        %{"m" => 20, "p" => 2},
        %{"m" => 20, "p" => 4},
        %{"m" => 15, "p" => 0},
        %{"m" => 20, "p" => 0}
      ]
      |> Enum.map(&type/1)
      |> Enum.sort_by(&TestType.sort_key/1)
      |> Enum.map(&TestType.label/1)

    assert types == [
             "20 m",
             "20 m · Treadmill",
             "20 m · 8.5, 9",
             "20 m · 8.5, 9.5",
             "15 m",
             "UK police",
             "UK police (printed)",
             "25 m"
           ]
  end

  test "where a score is in levels, as the phone's chart has it" do
    # Level 7 of the 20 m table has 10 shuttles.
    assert TestType.level_position(20, 7, 5, {:preset, 0}) == 7.5
    # A level run to its end is the next.
    assert TestType.level_position(20, 8, 11, {:preset, 0}) == 9.0
    assert TestType.level_position(20, 0, 0, {:preset, 0}) == 0
    # The police test's level 5 has 9 shuttles.
    assert_in_delta TestType.level_position(15, 5, 3, {:preset, 3}), 5 + 3 / 9, 1.0e-9
    # Both have the recording's 17 levels.
    for p <- [3, 5] do
      assert length(TestType.shuttles(15, {:preset, p})) == 17
      assert TestType.level_position(15, 16, 13, {:preset, p}) == 17.0
    end

    # Other courses: the fewest shuttles that make a level last over a minute.
    assert TestType.shuttles(25, {:preset, 0}) |> hd() == 6
    assert TestType.shuttles(20, TestType.prog("t8.5x7;9x8")) == [7, 8]
  end
end
