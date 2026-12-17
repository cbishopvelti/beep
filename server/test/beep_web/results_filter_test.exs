defmodule BeepWeb.ResultsFilterTest do
  use ExUnit.Case, async: true

  alias BeepWeb.ResultsFilter

  @keys ["20/0/0", "15/0/0", "15/3/0"]

  test "types are picked and taken off; the last one off, or every one on, is All" do
    f = ResultsFilter.tap([], "15/0/0", @keys)
    assert f == ["15/0/0"]
    f = ResultsFilter.tap(f, "15/3/0", @keys)
    assert f == ["15/0/0", "15/3/0"]
    assert ResultsFilter.tap(f, "15/0/0", @keys) == ["15/3/0"]
    assert ResultsFilter.tap(["15/3/0"], "15/3/0", @keys) == []
    assert ResultsFilter.tap(f, "20/0/0", @keys) == []
    assert ResultsFilter.tap(f, :all, @keys) == []
  end

  test "what shows" do
    assert ResultsFilter.shows?([], "20/0/0")
    assert ResultsFilter.shows?(["20/0/0"], "20/0/0")
    refute ResultsFilter.shows?(["15/0/0"], "20/0/0")
    assert ResultsFilter.keep(["15/0/0", "gone"], @keys) == ["15/0/0"]
    assert ResultsFilter.keep(nil, @keys) == []
  end
end
