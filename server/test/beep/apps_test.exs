defmodule Beep.AppsTest do
  use ExUnit.Case, async: true

  test "a build's versionCode is the minute it was built, from the start of 2026" do
    assert Beep.Apps.built_at(0) == nil
    assert Beep.Apps.built_at(nil) == nil
    assert Beep.Apps.built_at(1) == ~U[2026-01-01 00:01:00Z]
    # 16 Dec 2026, 09:30 UTC.
    assert Beep.Apps.built_at(503_130) == ~U[2026-12-16 09:30:00Z]
  end
end
