defmodule Beep.ResultsTest do
  use Beep.DataCase, async: true

  import Beep.AccountsFixtures

  alias Beep.Results

  @entry %{
    "f" => "beeptest.1765880000.csv",
    "t" => 1_765_880_000_123,
    "m" => 20,
    "p" => 0,
    "l" => 9,
    "s" => 4,
    "d" => 1480,
    "dur" => 543,
    "max" => 187,
    "avg" => 160
  }

  test "a result's id is made from the account and its log's name, the same each time" do
    owner = "0b0c6a8e-3f2d-4b7e-9a51-2a1f3c4d5e6f"
    id = Results.id(owner, "beeptest.1765880000.csv")

    assert id == Results.id(String.upcase(owner), "beeptest.1765880000.csv")
    assert id != Results.id(owner, "beeptest.1765880001.csv")
    assert id != Results.id(Ecto.UUID.generate(), "beeptest.1765880000.csv")
    # A version 8 UUID (RFC 9562), variant 10.
    assert <<_::binary-size(14), "8", _::binary-size(4), v, _::binary>> = id
    assert v in ~c"89ab"

    # The phone's server::result_id makes the same (its test in android/src/server.rs checks this one).
    assert id == "6fb0fdf2-b5fd-8a47-a487-4fa9be58ecdf"
  end

  test "lists the user's results newest first, with edits, notes and the speeds in words" do
    user = user_fixture()
    other = user_fixture()

    Results.put(user.id, @entry, note: "Windy", edit: {9, 6})

    Results.put(
      user.id,
      %{
        @entry
        | "f" => "beepphone.1765990000.csv",
          "t" => 1_765_990_000_000,
          "p" => 3,
          "m" => 15,
          "max" => 0,
          "avg" => 0
      }
    )

    Results.put(other.id, @entry)

    assert [phone, watch] = Results.list(user.id)

    assert %{score: "9.6", recorded: "9.4", note: "Windy", course: 20, distance: 1480} = watch
    assert watch.speeds == "8.0, 9.0, 9.5... km/h"
    assert watch.avg == 160 and watch.max == 187
    refute watch.on_phone

    assert %{on_phone: true, speeds: "UK police test", avg: nil, max: nil, recorded: nil} = phone
  end

  test "a result deleted here is marked deleted, its log dropped, and gone from the list" do
    user = user_fixture()
    r = Results.put(user.id, @entry, log: "t,hr\n0,90\n")

    assert {:error, :not_found} = Results.delete(user_fixture().id, r.id)
    assert :ok = Results.delete(user.id, r.id)
    assert Results.list(user.id) == []

    row = Repo.get!(Results.Result, r.id)
    assert row.deleted and row.log == nil
    assert {:error, :not_found} = Results.delete(user.id, r.id)
  end

  test "the police test on the printed times is said in words" do
    user = user_fixture()
    Results.put(user.id, %{@entry | "m" => 15, "p" => 5})
    assert [%{speeds: "UK police test, printed times"}] = Results.list(user.id)
  end

  test "custom speeds and tables are said in words" do
    user = user_fixture()
    Results.put(user.id, %{@entry | "p" => [8.5, 0.25]})

    Results.put(user.id, %{
      @entry
      | "f" => "beeptest.1.csv",
        "t" => 1,
        "p" => "t8.5x7;9x8;9.5x8;10x9"
    })

    assert [%{speeds: "8.5, 8.75, 9.0... km/h"}, %{speeds: "Custom table, 8.5, 9.0, 9.5... km/h"}] =
             Results.list(user.id)
  end

  test "a test stopped in a step back says how far into it" do
    user = user_fixture()
    # 40 shuttles to the end of level 4, then a step back of 4 (half of level 2's 8).
    stopped = fn shuttles, l, s, p ->
      f = "beeptest.#{System.unique_integer([:positive])}.csv"
      entry = %{@entry | "f" => f, "p" => p, "l" => l, "s" => s, "d" => shuttles * 20}
      r = Results.put(user.id, entry)
      found = Enum.find(Results.list(user.id), &(&1.id == r.id))
      send(self(), {:completed, found.completed})
      found.score
    end

    completed = fn shuttles, l, s, p ->
      stopped.(shuttles, l, s, p)
      assert_received {:completed, n}
      n
    end

    # Levels 1 to 4 and the steps back after 2 and 3, then the one after 4 too.
    assert completed.(40, 5, 0, "a2x50:0") == 6
    assert completed.(43, 5, 0, "a2x50:0") == 6
    assert completed.(44, 5, 0, "a2x50:0") == 7
    assert completed.(45, 5, 1, "a2x50:0") == 7
    assert completed.(7, 2, 0, "a2x50:0") == 1
    assert completed.(43, 5, 0, 0) == 4
    assert completed.(3, 1, 3, 0) == 0

    assert stopped.(40, 5, 0, "a2x50:0") == "4.9"
    assert stopped.(43, 5, 0, "a2x50:0") == "4.9+3"
    assert stopped.(44, 5, 0, "a2x50:0") == "5.0"
    assert stopped.(45, 5, 1, "a2x50:0") == "5.1"
    # After level 2, the first there is.
    assert stopped.(16, 3, 0, "a2x50:0") == "2.8+1"
    assert stopped.(7, 2, 0, "a2x50:0") == "2.0"
    assert stopped.(43, 5, 0, 0) == "5.0"
  end

  test "interval training has intervals, not a score, and no course or distance" do
    user = user_fixture()
    Results.put(user.id, %{@entry | "p" => "i4x240x180", "l" => 4, "s" => 1, "d" => 0})
    assert [r] = Results.list(user.id)

    assert {r.score, r.speeds, r.course, r.distance} ==
             {"4 intervals", "4 × 4:00 hard, 3:00 recovery", nil, nil}

    assert BeepWeb.ResultsPage.test(r) == "4 × 4:00 hard, 3:00 recovery"
    refute BeepWeb.ResultsPage.facts(r) =~ " m "
  end

  test "alternating levels are said after their speeds" do
    for {p, words} <- [
          {"a2x50:0", "8.0, 9.0, 9.5... km/h · alternating (2 back, 50%)"},
          {"a3x40:8.5+0.25", "8.5, 8.75, 9.0... km/h · alternating (3 back, 40%)"},
          {"a2x50:3", "UK police test · alternating (2 back, 50%)"},
          {"a2x50:t8.5x7;9x8;9.5x8",
           "Custom table, 8.5, 9.0, 9.5... km/h · alternating (2 back, 50%)"},
          {"a?", "Other speeds"}
        ] do
      user = user_fixture()
      Results.put(user.id, %{@entry | "p" => p})
      assert [%{speeds: ^words}] = Results.list(user.id)
    end
  end
end
