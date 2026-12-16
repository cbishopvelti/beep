defmodule Beep.Apps do
  @moduledoc """
  Settings for the Apps page (`BeepWeb.AppsPage`): the phone app's versions (`Beep.Apks`, built
  here from a branch by `Beep.Apks.Builder`, or uploaded) and installing them on phones with adb
  (`Beep.Apps.Adb`).

  Both run commands on this machine (git, Gradle, adb), so they're only for the server's first
  account (`Beep.Accounts.first_user?/1`), and adb only when `:adb` isn't turned off
  (`config :beep, Beep.Apps, adb: false`, or `BEEP_ADB=0`).
  """

  @package "com.cbishopvelti.beep"

  @doc "The phone app's Android package."
  def android_package, do: @package

  @doc "Whether this server runs adb for the Apps page."
  def adb_install?, do: config(:adb) != false

  @doc false
  def adb_path, do: config(:adb_path)

  @doc """
  When a build with this `versionCode` was made: the phone app's code is the minute it was built,
  counted from the start of 2026 (`android/app/build.gradle.kts`, `buildMinute`).
  """
  def built_at(code) when is_integer(code) and code > 0,
    do: DateTime.from_unix!(1_767_225_600 + code * 60)

  def built_at(_), do: nil

  @doc false
  def config(key), do: Application.get_env(:beep, __MODULE__, [])[key]
end
