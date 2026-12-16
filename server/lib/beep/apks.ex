defmodule Beep.Apks do
  @moduledoc """
  The phone app's versions this server keeps, to install on a phone with adb (`Beep.Apps.Adb`)
  or download: APKs built here from a branch (`Beep.Apks.Builder`) or uploaded on the Apps page.

  Each is a folder in `dir/0`, named by its id, with `beep.apk` and `version.json`:

      {"id": "28745123-1a2b3c4", "code": 28745123, "name": "0.1.0", "source": "build",
       "ref": "feat/sync-server", "commit": "1a2b3c4d...", "subject": "Results sync",
       "watch": "0.0.19", "added": 1765880000, "size": 41234567}

  `code` is the APK's `versionCode`, the minute it was built (`Beep.Apps.built_at/1`), which is
  what Android compares: a phone takes a higher one over a lower one, and refuses to go back
  without uninstalling, which would delete its results (`Beep.Apps.Adb.install/2` never does).
  `watch` is the watch app the APK carries (`metadata.json`'s version at that commit), so the
  page can say which watch app a phone gets with it. An upload has no `ref` or `commit`, and its
  `code` and `name` come from aapt2 when the Android SDK is here, else are nil.

  Every version is listed newest build first; the page's Delete removes one.
  """

  @doc """
  Where the versions are kept: `config :beep, Beep.Apks, dir: ...` (`BEEP_APK_DIR`), else
  `apks` in the server's `tmp/` (dev and tests).
  """
  def dir do
    Application.get_env(:beep, __MODULE__, [])[:dir] ||
      Path.expand("../../tmp/apks", __DIR__)
  end

  @doc "Where the Apps page hears of versions added and removed, and of a build's progress."
  def channel, do: :apks

  @doc "Every version, newest build first."
  def list do
    case File.ls(dir()) do
      {:ok, names} ->
        names
        |> Enum.flat_map(fn name ->
          case read(name) do
            {:ok, v} -> [v]
            _ -> []
          end
        end)
        |> Enum.sort_by(&{&1.code || 0, &1.added || 0}, :desc)

      _ ->
        []
    end
  end

  @doc "One version by its id: `{:ok, version}` or `:error`."
  def get(id) do
    if valid_id?(id), do: read(id), else: :error
  end

  @doc "The APK file of a version, or nil."
  def apk_path(%{id: id}), do: apk_path(id)

  def apk_path(id) when is_binary(id) do
    path = Path.join([dir(), id, "beep.apk"])
    if valid_id?(id) and File.regular?(path), do: path
  end

  @doc """
  Keeps the APK at `from` as a new version with `meta` (`:code`, `:name`, `:source`, `:ref`,
  `:commit`, `:subject`, `:watch`): copies it in, writes its `version.json`, and tells open Apps
  pages. A version with the same id (a build of the same commit made the same minute) is
  replaced. Returns `{:ok, version}`.
  """
  def add(from, meta) do
    code = meta[:code]
    tail = if meta[:commit], do: String.slice(meta[:commit], 0, 7), else: random()
    id = "#{code || 0}-#{tail}"
    folder = Path.join(dir(), id)

    with :ok <- File.mkdir_p(folder),
         :ok <- File.cp(from, Path.join(folder, "beep.apk")),
         {:ok, %{size: size}} <- File.stat(Path.join(folder, "beep.apk")) do
      version =
        meta
        |> Map.new()
        |> Map.take([:code, :name, :source, :ref, :commit, :subject, :watch])
        |> Map.merge(%{id: id, added: System.system_time(:second), size: size})

      File.write!(Path.join(folder, "version.json"), Jason.encode!(version, pretty: true))
      changed()
      read(id)
    end
  end

  @doc "Removes a version and its APK."
  def delete(id) do
    if valid_id?(id) and File.dir?(Path.join(dir(), id)) do
      File.rm_rf!(Path.join(dir(), id))
      changed()
      :ok
    else
      {:error, :not_found}
    end
  end

  @doc "The version whose `versionCode` is `code` (what a phone has installed), or nil."
  def by_code(versions, code) when is_integer(code),
    do: Enum.find(versions, &(&1.code == code))

  def by_code(_versions, _code), do: nil

  @doc """
  What an APK file says of itself, from the Android SDK's aapt2 (`dump badging`):
  `%{code: 28745123, name: "0.1.0", package: "com.cbishopvelti.beep"}`, or `{:error, message}`
  when there's no aapt2 here or it can't read the file.
  """
  def badging(path) do
    case aapt2() do
      nil ->
        {:error, "aapt2 isn't here (it comes with the Android SDK's build-tools)."}

      aapt2 ->
        case Beep.Apks.Cmd.run(aapt2, ["dump", "badging", path], timeout: 30_000) do
          {:ok, out} ->
            case Regex.run(
                   ~r/package: name='([^']+)' versionCode='(\d+)' versionName='([^']*)'/,
                   out
                 ) do
              [_, package, code, name] ->
                {:ok, %{package: package, code: String.to_integer(code), name: name}}

              nil ->
                {:error, "aapt2 didn't say what the APK is."}
            end

          {:error, out} ->
            {:error, "aapt2 couldn't read it: " <> String.slice(out, 0, 300)}
        end
    end
  end

  # The newest aapt2 in the Android SDK's build-tools (their folders are versions, 35.0.0 and on,
  # so they sort as text).
  defp aapt2 do
    System.find_executable("aapt2") ||
      (Beep.Apks.Builder.android_home() || "/nonexistent")
      |> Path.join("build-tools/*/aapt2")
      |> Path.wildcard()
      |> Enum.sort(:desc)
      |> List.first()
  end

  defp read(id) do
    with {:ok, json} <- File.read(Path.join([dir(), id, "version.json"])),
         {:ok, %{} = v} <- Jason.decode(json),
         true <- File.regular?(Path.join([dir(), id, "beep.apk"])) do
      {:ok,
       %{
         id: id,
         code: v["code"],
         name: v["name"],
         source: v["source"] || "build",
         ref: v["ref"],
         commit: v["commit"],
         subject: v["subject"],
         watch: v["watch"],
         added: v["added"],
         size: v["size"]
       }}
    else
      _ -> :error
    end
  end

  defp valid_id?(id), do: is_binary(id) and String.match?(id, ~r/^\d+-[0-9a-z]{4,40}$/)

  defp random, do: :crypto.strong_rand_bytes(4) |> Base.encode16(case: :lower)

  @doc false
  def changed(params \\ %{}) do
    if Hologram.enabled?(),
      do: Hologram.Realtime.broadcast_action(channel(), :apks_changed, params)

    :ok
  end
end
