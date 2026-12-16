defmodule Beep.Apks.Cmd do
  @moduledoc """
  Runs a command on this machine for the Apps page (git, Gradle, aapt2), passing each line it
  prints to `on_line` as it comes, and stopping it after `timeout` ms. Never raises: the result
  is `{:ok, output}` or `{:error, output}`, the output being its last 200 lines.
  """

  @keep 200

  def run(exe, args, opts \\ []) do
    on_line = Keyword.get(opts, :on_line, fn _ -> :ok end)
    timeout = Keyword.get(opts, :timeout, 60_000)

    port_opts =
      [:binary, :exit_status, :stderr_to_stdout, :hide, {:line, 4096}, args: args] ++
        if(dir = opts[:cd], do: [cd: dir], else: []) ++
        if(env = opts[:env], do: [env: for({k, v} <- env, do: {~c"#{k}", ~c"#{v}"})], else: [])

    case executable(exe) do
      nil ->
        {:error, "#{exe} isn't installed here."}

      path ->
        try do
          port = Port.open({:spawn_executable, path}, port_opts)
          collect(port, [], "", System.monotonic_time(:millisecond) + timeout, timeout, on_line)
        rescue
          e -> {:error, "#{exe} couldn't run: #{Exception.message(e)}"}
        end
    end
  end

  defp executable(exe) do
    if String.contains?(exe, "/"),
      do: if(File.exists?(exe), do: exe),
      else: System.find_executable(exe)
  end

  defp collect(port, lines, partial, deadline, timeout, on_line) do
    left = max(deadline - System.monotonic_time(:millisecond), 0)

    receive do
      {^port, {:data, {:noeol, part}}} ->
        collect(port, lines, partial <> part, deadline, timeout, on_line)

      {^port, {:data, {:eol, part}}} ->
        line = partial <> part
        on_line.(line)
        collect(port, Enum.take([line | lines], @keep), "", deadline, timeout, on_line)

      {^port, {:exit_status, status}} ->
        out = lines |> Enum.reverse() |> Enum.join("\n") |> String.trim()
        if status == 0, do: {:ok, out}, else: {:error, out}
    after
      left ->
        kill(port)
        {:error, "Stopped after #{div(timeout, 1000)} seconds without finishing."}
    end
  end

  defp kill(port) do
    case Port.info(port, :os_pid) do
      {:os_pid, pid} -> System.cmd("kill", ["-9", Integer.to_string(pid)], stderr_to_stdout: true)
      nil -> :ok
    end

    try do
      Port.close(port)
    rescue
      ArgumentError -> :ok
    end
  end
end
