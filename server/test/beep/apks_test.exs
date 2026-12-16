defmodule Beep.ApksTest do
  # Not async: the versions are files in one folder.
  use ExUnit.Case, async: false

  alias Beep.Apks

  setup do
    File.rm_rf!(Apks.dir())
    apk = Path.join(System.tmp_dir!(), "beep-test-#{System.unique_integer([:positive])}.apk")
    File.write!(apk, "PK\x03\x04 not really an APK")
    on_exit(fn -> File.rm(apk) end)
    {:ok, apk: apk}
  end

  test "keeps a version, lists the newest build first, and deletes one", %{apk: apk} do
    assert Apks.list() == []

    {:ok, old} =
      Apks.add(apk, %{code: 100, name: "0.1.0", source: "build", ref: "main", commit: "aaaaaaa1"})

    {:ok, new} =
      Apks.add(apk, %{
        code: 200,
        name: "0.1.0",
        source: "build",
        ref: "feat/x",
        commit: "bbbbbbbb2",
        subject: "X",
        watch: "0.0.19"
      })

    assert new.id == "200-bbbbbbb"

    assert [
             %{id: "200-bbbbbbb", ref: "feat/x", watch: "0.0.19", subject: "X"},
             %{id: "100-aaaaaaa"}
           ] =
             Apks.list()

    assert File.read!(Apks.apk_path(new.id)) == File.read!(apk)
    assert Apks.by_code(Apks.list(), 100).id == old.id
    assert Apks.by_code(Apks.list(), 300) == nil

    assert :ok = Apks.delete(old.id)
    assert [%{id: "200-bbbbbbb"}] = Apks.list()
    assert {:error, :not_found} = Apks.delete(old.id)
  end

  test "an id that isn't one names no file" do
    for id <- ["../etc", "1-../../x", "", "abc", "1-AB"] do
      assert Apks.apk_path(id) == nil
      assert Apks.get(id) == :error
      assert Apks.delete(id) == {:error, :not_found}
    end
  end

  test "only branch names are built" do
    assert Beep.Apks.Builder.branch?("main")
    assert Beep.Apks.Builder.branch?("feat/sync-server")

    for bad <- ["-x", "--upload-pack=evil", "a..b", "x.lock", "x/", "", "a b", "a;b"] do
      refute Beep.Apks.Builder.branch?(bad)
    end
  end
end
