defmodule Beep.Apks.Builder do
  @moduledoc """
  Builds the phone app from a branch of the beep repo, here, and keeps the APK as a version
  (`Beep.Apks`), one build at a time:

    1. fetches the branch from `origin` into the checkout at `:repo` (`git fetch`);
    2. checks its commit out in a worktree of its own (`<apk dir>/../apk-build`, made once with
       `git worktree add` and kept, so Gradle and Cargo reuse what they built last time), leaving
       the checkout itself as it is;
    3. links bdb beside the worktree (the phone app's Cargo.toml has it at `../../bdb` from
       `android/`), from beside `:repo` or `:bdb`;
    4. runs Gradle's `assembleDebug` in its `android/` (`-PrustTargets=arm64-v8a`, a phone's ABI,
       unless `:rust_targets` says otherwise), with the Android SDK, NDK and JDK from `:env`
       (`ANDROID_HOME`, `ANDROID_NDK_HOME`, `JAVA_HOME`; found in their usual places when not
       set);
    5. keeps `app/build/outputs/apk/debug/app-debug.apk` with its versionCode and versionName
       (from Gradle's `output-metadata.json`), the branch, commit and its subject, and the watch
       app it carries (`metadata.json`'s version).

  The Apps page starts a build (`start/1`) and shows how it's going (`status/0`, and
  `:build_progress` on `Beep.Apks.channel/0` with each line Gradle prints).

  Settings: `config :beep, Beep.Apks.Builder, repo: ..., bdb: ..., remote: "origin",
  rust_targets: "arm64-v8a", env: %{...}` (`BEEP_REPO`, `BEEP_BDB`, `BEEP_RUST_TARGETS`, and the
  variables above). In dev
  `:repo` is this checkout.
  """

  use GenServer

  alias Beep.Apks
  alias Beep.Apks.Cmd

  # A whole build from nothing (Rust for one ABI, Gradle) takes several minutes.
  @build_timeout 40 * 60_000
  @git_timeout 5 * 60_000
  # The lines of the build's output the page shows.
  @tail 40

  def start_link(opts), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  @doc """
  Starts building `ref` (a branch name): `:ok`, or `{:error, message}` when one is already
  building or the name isn't a branch's.
  """
  def start(ref) do
    ref = String.trim(ref || "")

    if branch?(ref),
      do: GenServer.call(__MODULE__, {:start, ref}),
      else: {:error, "That isn't a branch name."}
  end

  @doc """
  How building is going: `%{building: ref | nil, step: "Fetching" | ..., started: unix s,
  lines: [last lines of output], last: %{ref, ok, message, version_id, finished} | nil}`.
  """
  def status, do: GenServer.call(__MODULE__, :status)

  @doc """
  The branches of the repo's `origin`, as `git ls-remote --heads` lists them, `main` first:
  `{:ok, ["main", "feat/x", ...]}` or `{:error, message}`.
  """
  def branches do
    with {:ok, repo} <- repo(),
         {:ok, out} <-
           Cmd.run("git", ["-C", repo, "ls-remote", "--heads", remote()], timeout: 30_000) do
      names =
        out
        |> String.split("\n", trim: true)
        |> Enum.flat_map(fn line ->
          case String.split(line, "\trefs/heads/") do
            [_, name] -> [name]
            _ -> []
          end
        end)
        |> Enum.sort_by(&{&1 != "main", &1})

      {:ok, names}
    end
  end

  @doc "Where the Android SDK is: `ANDROID_HOME`, or `~/Android/Sdk`, when it's there."
  def android_home do
    env()["ANDROID_HOME"]
  end

  ## Server

  @impl true
  def init(_opts) do
    {:ok, %{building: nil, step: nil, started: nil, lines: [], last: nil, task: nil}}
  end

  @impl true
  def handle_call({:start, _ref}, _from, %{building: building} = state) when building != nil,
    do: {:reply, {:error, "#{building} is building. Wait for it to finish."}, state}

  def handle_call({:start, ref}, _from, state) do
    me = self()
    task = Task.Supervisor.async_nolink(Beep.TaskSupervisor, fn -> build(ref, me) end)

    state = %{
      state
      | building: ref,
        step: "Starting",
        started: System.system_time(:second),
        lines: [],
        task: task.ref
    }

    broadcast(state)
    {:reply, :ok, state}
  end

  def handle_call(:status, _from, state), do: {:reply, public(state), state}

  @impl true
  def handle_info({:step, step}, state) do
    state = %{state | step: step, lines: []}
    broadcast(state)
    {:noreply, state}
  end

  def handle_info({:line, line}, state) do
    state = %{state | lines: Enum.take([line | state.lines], @tail)}
    # Lines come fast: the page hears of them a few times a second at most.
    unless state[:tick], do: Process.send_after(self(), :tick, 300)
    {:noreply, Map.put(state, :tick, true)}
  end

  def handle_info(:tick, state) do
    broadcast(state)
    {:noreply, Map.put(state, :tick, nil)}
  end

  def handle_info({ref, result}, %{task: ref} = state) do
    Process.demonitor(ref, [:flush])
    finish(state, result)
  end

  def handle_info({:DOWN, ref, :process, _pid, reason}, %{task: ref} = state),
    do: finish(state, {:error, "The build crashed: #{inspect(reason)}"})

  def handle_info(_msg, state), do: {:noreply, state}

  defp finish(state, result) do
    last =
      case result do
        {:ok, version} ->
          %{
            ref: state.building,
            ok: true,
            message: "Built #{version.id}.",
            version_id: version.id
          }

        {:error, message} ->
          %{ref: state.building, ok: false, message: message, version_id: nil}
      end

    state = %{
      state
      | building: nil,
        step: nil,
        task: nil,
        last: Map.put(last, :finished, System.system_time(:second))
    }

    broadcast(state)
    {:noreply, state}
  end

  defp public(state) do
    %{
      building: state.building,
      step: state.step,
      started: state.started,
      lines: Enum.reverse(state.lines),
      last: state.last
    }
  end

  defp broadcast(state), do: Apks.changed(%{build: public(state)})

  ## The build, in a task

  defp build(ref, server) do
    step = fn s -> send(server, {:step, s}) end
    line = fn l -> send(server, {:line, l}) end

    with {:ok, repo} <- repo(),
         _ = step.("Fetching #{ref}"),
         {:ok, _} <-
           git(repo, ["fetch", remote(), "+refs/heads/#{ref}:refs/beep-server/#{ref}"], line),
         {:ok, commit} <- git(repo, ["rev-parse", "refs/beep-server/#{ref}^{commit}"], line),
         {:ok, subject} <- git(repo, ["log", "-1", "--format=%s", commit], line),
         _ = step.("Checking out #{String.slice(commit, 0, 7)}"),
         {:ok, tree} <- worktree(repo, commit, line),
         :ok <- link_bdb(tree, repo),
         _ = step.("Building with Gradle"),
         {:ok, _} <- gradle(tree, line),
         _ = step.("Keeping the APK"),
         {:ok, apk, meta} <- output(tree) do
      Apks.add(apk, %{
        code: meta["versionCode"],
        name: meta["versionName"],
        source: "build",
        ref: ref,
        commit: commit,
        subject: subject,
        watch: watch_version(tree)
      })
    end
  end

  defp git(repo, args, line),
    do: Cmd.run("git", ["-C", repo | args], timeout: @git_timeout, on_line: line) |> trimmed()

  defp trimmed({:ok, out}), do: {:ok, String.trim(out)}
  defp trimmed({:error, out}), do: {:error, "git failed: " <> out}

  # The build's own worktree, at `commit`. Made the first time; after that moved to the commit,
  # keeping what isn't tracked (Gradle's and Cargo's build folders) so they're reused.
  defp worktree(repo, commit, line) do
    tree = Path.join(Path.dirname(Apks.dir()), "apk-build")

    if File.exists?(Path.join(tree, ".git")) do
      with {:ok, _} <- git(tree, ["checkout", "--force", "--detach", commit], line),
           {:ok, _} <- git(tree, ["clean", "-fd", "--", "."], line),
           do: {:ok, tree}
    else
      File.mkdir_p!(Path.dirname(tree))
      _ = git(repo, ["worktree", "prune"], line)

      with {:ok, _} <- git(repo, ["worktree", "add", "--force", "--detach", tree, commit], line),
           do: {:ok, tree}
    end
  end

  # The phone app's Cargo.toml has bdb at ../../bdb from android/: a sibling of the checkout. The
  # worktree's sibling is a link to the one beside the repo (or `:bdb`, BEEP_BDB).
  defp link_bdb(tree, repo) do
    bdb = config()[:bdb] || Path.expand("../bdb", repo)
    link = Path.join(Path.dirname(tree), "bdb")

    cond do
      not File.dir?(Path.join(bdb, "rust/crates/bdb")) ->
        {:error,
         "bdb isn't at #{bdb}: clone https://github.com/cbishopvelti/bdb there, or set BEEP_BDB."}

      File.read_link(link) == {:ok, bdb} ->
        :ok

      # A checkout of its own there.
      File.dir?(link) and File.read_link(link) == {:error, :einval} ->
        :ok

      true ->
        _ = File.rm(link)

        case File.ln_s(bdb, link) do
          :ok -> :ok
          {:error, why} -> {:error, "Can't link bdb at #{link}: #{:file.format_error(why)}"}
        end
    end
  end

  defp gradle(tree, line) do
    android = Path.join(tree, "android")
    env = env()

    cond do
      env["JAVA_HOME"] == nil ->
        {:error, "No JDK found: set JAVA_HOME (JDK 17)."}

      env["ANDROID_HOME"] == nil ->
        {:error, "No Android SDK found: set ANDROID_HOME."}

      true ->
        Cmd.run(
          Path.join(android, "gradlew"),
          [
            "assembleDebug",
            "-PrustTargets=#{rust_targets()}",
            "--no-daemon",
            "--console=plain"
          ],
          cd: android,
          env: env,
          timeout: @build_timeout,
          on_line: line
        )
        |> case do
          {:ok, out} -> {:ok, out}
          {:error, out} -> {:error, "Gradle failed:\n" <> last_lines(out, 15)}
        end
    end
  end

  defp output(tree) do
    folder = Path.join(tree, "android/app/build/outputs/apk/debug")
    apk = Path.join(folder, "app-debug.apk")

    with true <- File.regular?(apk) || {:error, "Gradle finished but made no APK at #{apk}."},
         {:ok, json} <- File.read(Path.join(folder, "output-metadata.json")),
         {:ok, %{"elements" => [element | _]}} <- Jason.decode(json) do
      {:ok, apk, element}
    else
      {:error, message} when is_binary(message) -> {:error, message}
      _ -> {:ok, apk, %{}}
    end
  end

  defp watch_version(tree) do
    with {:ok, json} <- File.read(Path.join(tree, "metadata.json")),
         {:ok, %{"version" => v}} <- Jason.decode(json) do
      v
    else
      _ -> nil
    end
  end

  defp last_lines(text, n), do: text |> String.split("\n") |> Enum.take(-n) |> Enum.join("\n")

  ## Settings

  defp config, do: Application.get_env(:beep, __MODULE__, [])

  defp repo do
    case config()[:repo] do
      nil -> {:error, "No beep checkout to build from: set BEEP_REPO."}
      repo -> if File.dir?(repo), do: {:ok, repo}, else: {:error, "#{repo} isn't there."}
    end
  end

  defp remote, do: config()[:remote] || "origin"

  defp rust_targets, do: config()[:rust_targets] || "arm64-v8a"

  @doc false
  # The build's environment: what's configured, else the usual places on Linux and macOS.
  def env do
    given = config()[:env] || %{}
    home = System.user_home() || "/nonexistent"

    sdk =
      first_dir([
        given["ANDROID_HOME"],
        System.get_env("ANDROID_HOME"),
        System.get_env("ANDROID_SDK_ROOT"),
        Path.join(home, "Android/Sdk"),
        Path.join(home, "Library/Android/sdk")
      ])

    # Unset, Gradle uses the app's own ndkVersion from the SDK (android/app/build.gradle.kts).
    ndk = first_dir([given["ANDROID_NDK_HOME"], System.get_env("ANDROID_NDK_HOME")])

    java =
      first_dir([
        given["JAVA_HOME"],
        System.get_env("JAVA_HOME"),
        # Where blink's bin/ensure-android-sdk puts its JDK.
        Path.join(home, ".local/share/blink/jdk-17")
      ])

    %{"ANDROID_HOME" => sdk, "ANDROID_NDK_HOME" => ndk, "JAVA_HOME" => java}
    |> Map.merge(Map.drop(given, ["ANDROID_HOME", "ANDROID_NDK_HOME", "JAVA_HOME"]))
    |> Enum.reject(fn {_k, v} -> v == nil end)
    |> Map.new()
  end

  defp first_dir(paths), do: Enum.find(paths, &(is_binary(&1) and &1 != "" and File.dir?(&1)))

  @doc false
  # A branch name git would take, and not one that could be read as an option or leave refs/.
  def branch?(ref) do
    String.match?(ref, ~r"^[A-Za-z0-9][A-Za-z0-9._/-]{0,199}$") and
      not String.contains?(ref, [".."]) and not String.ends_with?(ref, [".lock", "/", "."])
  end
end
