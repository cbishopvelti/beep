defmodule Beep.Apps.Adb do
  @moduledoc """
  The phones adb sees on this machine, for the Phones page (as blink's `Blink.Apps.Adb`): lists
  them, pairs and connects one over wireless debugging, says which build of the phone app each
  has, and installs the checkout's build (`Beep.Apps.android_build/0`) on one. Everything runs adb on the server's machine,
  so it all refuses unless `Beep.Apps.adb_install?/0`.

  Each returns `{:ok, ...}` or `{:error, message}`, the message being adb's own output where there
  is one.
  """

  alias Beep.Apps

  # How long each kind of adb call may take before it's stopped. pair and connect wait on the
  # network, and a wrong address must give up quickly rather than leave the page waiting.
  @timeouts %{
    install: 180_000,
    devices: 15_000,
    pair: 20_000,
    connect: 20_000,
    disconnect: 5_000,
    mdns: 5_000
  }
  # How long the phone's address gets to answer before adb is run at all.
  @reach_timeout 4_000

  @doc """
  The phones adb sees: `%{serial, state, model, wireless}`. `state` is "device" when it's ready,
  else "unauthorized" (accept the prompt on the phone) or "offline".
  """
  def devices do
    with {:ok, output} <- run(:devices, ["devices", "-l"]) do
      {:ok,
       output
       |> String.split("\n", trim: true)
       |> Enum.drop_while(&(not String.starts_with?(&1, "List of devices")))
       |> Enum.drop(1)
       |> Enum.flat_map(&parse_device/1)
       |> one_per_phone()}
    end
  end

  # adb can see one phone several ways: over USB, at the ip:port typed into Connect, and at the
  # mDNS name it connects to by itself after pairing. Show each phone once: by USB if it's
  # plugged in, else by its address, else by its mDNS name.
  defp one_per_phone(devices) do
    if length(devices) > 1 and Enum.any?(devices, & &1.wireless) do
      devices
      |> Enum.with_index()
      |> Enum.group_by(fn {d, _} -> phone_id(d) end)
      |> Enum.map(fn {_id, entries} ->
        {best, i} = Enum.min_by(entries, fn {d, i} -> {rank(d), i} end)
        {%{best | serials: Enum.map(entries, fn {d, _} -> d.serial end)}, i}
      end)
      |> Enum.sort_by(fn {_, i} -> i end)
      |> Enum.map(fn {d, _} -> d end)
    else
      devices
    end
  end

  defp rank(%{wireless: false}), do: 0
  defp rank(%{state: "device", serial: serial}), do: if(mdns?(serial), do: 2, else: 1)
  defp rank(_), do: 3

  # The phone's own serial number: a USB serial is it, an mDNS name holds it
  # (adb-<serial>-<suffix>._adb-tls-connect._tcp), and an ip:port has to ask the phone.
  defp phone_id(%{wireless: false, serial: serial}), do: serial

  defp phone_id(%{serial: serial, state: state}) do
    case Regex.run(~r/^adb-([^-]+)-/, serial) do
      [_, id] ->
        id

      nil when state == "device" ->
        case run(:devices, ["-s", serial, "shell", "getprop", "ro.serialno"]) do
          {:ok, id} when id != "" -> id
          _ -> serial
        end

      nil ->
        serial
    end
  end

  defp mdns?(serial), do: String.contains?(serial, "._adb-tls")

  # adb's states, which are how a line's serial is told from the rest: the serial can have
  # spaces in it, since an mDNS name gets " (2)" when the phone announces itself again under a
  # name that's still taken (adb-<id>-<suffix> (2)._adb-tls-connect._tcp).
  defp device_line,
    do:
      ~r/^(.+?)\s+(device|offline|unauthorized|authorizing|connecting|bootloader|recovery|rescue|sideload|host|detached|unknown|no permissions)(?=\s|$)(.*)$/

  defp parse_device(line) do
    line = String.trim(line)

    case Regex.run(device_line(), line, capture: :all_but_first) do
      [serial, state, details] -> [device(serial, state, String.split(details))]
      nil -> parse_unknown(String.split(line))
    end
  end

  # A state adb didn't have when this was written: the serial is the first word.
  defp parse_unknown([serial, state | details]), do: [device(serial, state, details)]
  defp parse_unknown(_), do: []

  defp device(serial, state, details) do
    props = for d <- details, [k, v] <- [String.split(d, ":", parts: 2)], into: %{}, do: {k, v}

    %{
      serial: serial,
      state: state,
      model: String.replace(props["model"] || serial, "_", " "),
      # Wireless debugging serials are ip:port, or an mDNS name (adb-<id>._adb-tls-connect._tcp).
      wireless: String.contains?(serial, ":") or mdns?(serial),
      # Every serial adb has for this phone (see one_per_phone/1).
      serials: [serial]
    }
  end

  @doc """
  Which build of the phone app the phone with this serial has: `{:ok, %{code: 28745123, name:
  "0.1.0"}}` (its versionCode and versionName), `{:ok, nil}` when it isn't installed, or
  `{:error, message}`. Read with `adb shell dumpsys package`.
  """
  def installed_version(serial, package \\ nil) when is_binary(serial) and serial != "" do
    package = package || Apps.android_package()

    with {:ok, output} <- run(:devices, ["-s", serial, "shell", "dumpsys", "package", package]) do
      if String.contains?(output, "Package [#{package}]") do
        code =
          case Regex.run(~r/versionCode=(\d+)/, output) do
            [_, code] -> String.to_integer(code)
            nil -> nil
          end

        case Regex.run(~r/versionName=(\S+)/, output) do
          [_, name] -> {:ok, %{code: code, name: name}}
          nil -> {:error, "adb didn't say which version of the app the phone has."}
        end
      else
        {:ok, nil}
      end
    end
  end

  @doc """
  Installs the APK at `apk` on the phone with this serial (`adb -s <serial> install -r`), keeping
  the app's data. A phone with a newer build refuses an older one (INSTALL_FAILED_VERSION_DOWNGRADE):
  that's said, and never forced, since going back would mean uninstalling, which deletes the
  phone's results. Then points the phone's localhost at this server's port (`adb reverse`), so
  the app can reach it over USB too.
  """
  def install(serial, apk) when is_binary(serial) and serial != "" and is_binary(apk) do
    case run(:install, ["-s", serial, "install", "-r", apk]) do
      {:ok, output} ->
        port = BeepWeb.Endpoint.config(:http)[:port] || 2022
        _ = run(:devices, ["-s", serial, "reverse", "tcp:#{port}", "tcp:#{port}"])
        {:ok, output}

      {:error, output} ->
        if String.contains?(output, "INSTALL_FAILED_VERSION_DOWNGRADE"),
          do:
            {:error,
             "The phone has a newer build than this one. Android only goes back by " <>
               "uninstalling, which would delete the phone's results, so it wasn't installed."},
          else: {:error, output}
    end
  end

  @doc """
  Removes a phone connected over Wi-Fi from adb's list: disconnects each of its serials (its
  ip:port and its mDNS name). Only serials adb lists right now, and only wireless ones: a USB
  phone goes when it's unplugged. A phone that's still paired and has wireless debugging on can
  come back by itself, since adb connects to paired phones it finds on the network.
  """
  def disconnect(serials) when is_list(serials) do
    with {:ok, devices} <- devices() do
      known = for d <- devices, d.wireless, s <- d.serials, into: MapSet.new(), do: s

      case Enum.filter(serials, &MapSet.member?(known, &1)) do
        [] ->
          {:error, "That phone isn't connected over Wi-Fi any more."}

        serials ->
          serials
          |> Enum.map(&run(:disconnect, ["disconnect", &1]))
          |> Enum.find({:ok, "Disconnected."}, &match?({:error, _}, &1))
          |> case do
            {:ok, _} ->
              {:ok,
               "Disconnected. adb reconnects to paired phones it finds on the Wi-Fi, so if it " <>
                 "comes back, turn off Wireless debugging on the phone."}

            error ->
              error
          end
      end
    end
  end

  @doc """
  Pairs with a phone over wireless debugging: the address (ip:port) and six-digit code from the
  phone's "Pair device with pairing code".
  """
  def pair(address, code) do
    address = String.trim(address || "")
    code = String.trim(code || "")

    cond do
      not address?(address) ->
        {:error, "Enter the IP address and port the phone shows, like 192.168.1.20:37123."}

      not String.match?(code, ~r/^\d{6}$/) ->
        {:error, "Enter the six-digit pairing code the phone shows."}

      true ->
        with :ok <- reachable(address, "the pairing address") do
          run(:pair, ["pair", address, code])
          |> expect(~r/Successfully paired/i)
          |> remember(:pair, address)
        end
    end
  end

  @doc """
  A new pairing by QR code, as Android Studio does it: `%{name, password, text}`, `text` being
  what the QR code holds. The phone's "Pair device with QR code" scans it, then announces itself
  on the Wi-Fi under `name` (an mDNS `_adb-tls-pairing._tcp` service) for `pair_qr/3` to find.
  """
  def qr_pairing do
    name = "beep-" <> random(8)
    password = random(12)
    %{name: name, password: password, text: "WIFI:T:ADB;S:#{name};P:#{password};;"}
  end

  @doc """
  Whether adb can look for a phone on the Wi-Fi, as pairing by QR code needs: `:ok`, or
  `{:error, message}` saying why not (no adb here, or no mDNS), before a QR code is shown that
  could never pair.
  """
  def can_pair_by_qr do
    with {:ok, _} <- run(:mdns, ["mdns", "services"]), do: :ok
  end

  @doc """
  Looks for the phone that scanned the QR code from `qr_pairing/0`, for up to `wait` ms, and
  pairs with it when it's there: `{:ok, message}`, `{:error, message}`, or `:waiting` when it
  hasn't shown up yet (ask again).
  """
  def pair_qr(name, password, wait \\ 8_000) do
    if qr_name?(name) and qr_password?(password) do
      deadline = System.monotonic_time(:millisecond) + wait

      with {:ok, address} <- find_pairing(name, deadline) do
        run(:pair, ["pair", address, password])
        |> expect(~r/Successfully paired/i)
        |> remember(:pair, address)
        |> case do
          {:ok, _} ->
            {:ok,
             "Paired with the phone at #{host(address)}. It shows up under Phones once adb " <>
               "has connected to it, usually within a few seconds: press Refresh if it hasn't."}

          error ->
            error
        end
      end
    else
      {:error, "That QR code isn't one this page made. Show a new one."}
    end
  end

  # The address (ip:port) the phone announces for pairing under `name`, asking adb every second.
  defp find_pairing(name, deadline) do
    with {:ok, output} <- run(:mdns, ["mdns", "services"]) do
      case pairing_address(output, name) do
        nil ->
          if System.monotonic_time(:millisecond) + 1_000 < deadline do
            Process.sleep(1_000)
            find_pairing(name, deadline)
          else
            :waiting
          end

        address ->
          {:ok, address}
      end
    end
  end

  # adb mdns services lists "<name>\t<type>\t<ip:port>", one service a line.
  @doc false
  def pairing_address(output, name) do
    output
    |> String.split("\n", trim: true)
    |> Enum.find_value(fn line ->
      case Regex.run(~r/^(.+?)\s+_adb-tls-pairing\._tcp\.?\s+(\S+)\s*$/, String.trim(line)) do
        [_, ^name, address] -> if address?(address), do: address
        _ -> nil
      end
    end)
  end

  defp qr_name?(name), do: is_binary(name) and String.match?(name, ~r/^beep-[a-z0-9]{8}$/)

  defp qr_password?(password),
    do: is_binary(password) and String.match?(password, ~r/^[a-z0-9]{12}$/)

  # n letters and digits from 32 that can't be mistaken for each other.
  @alphabet "abcdefghijkmnpqrstuvwxyz23456789"

  defp random(n) do
    for <<byte <- :crypto.strong_rand_bytes(n)>>,
      into: "",
      do: binary_part(@alphabet, rem(byte, 32), 1)
  end

  @doc "Connects to a paired phone at the address (ip:port) on its Wireless debugging screen."
  def connect(address) do
    address = String.trim(address || "")

    if address?(address) do
      with :ok <- reachable(address, "that address") do
        # adb connect exits 0 even when it fails, so read what it says.
        case run(:connect, ["connect", address]) |> expect(~r/connected to/i) do
          {:ok, _} = ok ->
            remember(ok, :connect, address)

          error ->
            # Drop the attempt, so the phone doesn't linger in the list as offline.
            _ = run(:disconnect, ["disconnect", address])
            error
        end
      end
    else
      {:error,
       "Enter the IP address and port from the Wireless debugging screen, like 192.168.1.20:41234."}
    end
  end

  @doc """
  The addresses that last paired and connected, so the page can fill them in next time:
  `%{pair: "ip:port" | nil, connect: "ip:port" | nil}`. They're kept in the file at the
  `:adb_addresses_path` config (dev puts it in web/tmp), and nothing is kept without one.
  """
  def last_addresses do
    saved =
      with path when is_binary(path) <- Apps.config(:adb_addresses_path),
           {:ok, json} <- File.read(path),
           {:ok, %{} = saved} <- Jason.decode(json) do
        saved
      else
        _ -> %{}
      end

    %{pair: valid(saved["pair"]), connect: valid(saved["connect"])}
  end

  @doc "The host part of an ip:port address, with the brackets of an IPv6 one kept."
  def host(nil), do: nil

  def host(address) do
    case String.split(address, ":") do
      [_] -> nil
      parts -> parts |> Enum.drop(-1) |> Enum.join(":")
    end
  end

  defp valid(address) when is_binary(address), do: if(address?(address), do: address)
  defp valid(_), do: nil

  # Saves the address after it worked, and passes the result on either way.
  defp remember({:ok, _} = ok, kind, address) do
    with path when is_binary(path) <- Apps.config(:adb_addresses_path) do
      saved = last_addresses() |> Map.put(kind, address)

      try do
        File.mkdir_p!(Path.dirname(path))
        File.write!(path, Jason.encode!(saved))
      rescue
        # Not being able to remember isn't worth failing a pairing that worked.
        _ -> :ok
      end
    end

    ok
  end

  defp remember(error, _kind, _address), do: error

  # host:port, and not option-like: the address goes to adb as an argument.
  defp address?(address) do
    String.match?(address, ~r/^[A-Za-z0-9.\-\[\]:%]+:\d{1,5}$/) and
      not String.starts_with?(address, "-")
  end

  # Whether anything answers at host:port, before adb tries (and, for a mistyped address, waits).
  defp reachable(address, what) do
    if Apps.config(:adb_reach_check) == false,
      do: :ok,
      else: reach(address, what)
  end

  defp reach(address, what) do
    {host, port} = split_address(address)

    case :gen_tcp.connect(
           String.to_charlist(host),
           port,
           [:binary, active: false],
           reach_timeout()
         ) do
      {:ok, socket} ->
        :gen_tcp.close(socket)
        :ok

      {:error, reason} ->
        {:error,
         "Nothing answered at #{address} (#{:inet.format_error(reason)}). Check #{what} on the " <>
           "phone's Wireless debugging screen, and that the phone is on the same Wi-Fi."}
    end
  end

  defp split_address(address) do
    [port | rest] = address |> String.split(":") |> Enum.reverse()

    host =
      rest
      |> Enum.reverse()
      |> Enum.join(":")
      |> String.trim_leading("[")
      |> String.trim_trailing("]")

    {host, String.to_integer(port)}
  end

  defp expect({:ok, output}, pattern) do
    if String.match?(output, pattern) and not String.match?(output, ~r/failed|unable|cannot/i),
      do: {:ok, output},
      else: {:error, output}
  end

  defp expect(error, _pattern), do: error

  # Runs adb, giving up (and killing it) after the timeout for `kind`. Never raises: every outcome
  # is {:ok, output} or {:error, message}, so the page always hears back.
  defp run(kind, args) do
    with true <- Apps.adb_install?() || {:error, "Installing with adb is off on this server."},
         adb when is_binary(adb) <- adb() || {:error, "adb isn't installed here (or set ADB)."} do
      timeout = timeout(kind)

      try do
        port =
          Port.open({:spawn_executable, adb}, [
            :binary,
            :exit_status,
            :stderr_to_stdout,
            :hide,
            args: args
          ])

        collect(port, [], System.monotonic_time(:millisecond) + timeout, timeout)
      rescue
        e -> {:error, "adb couldn't run: #{Exception.message(e)}"}
      end
    end
  end

  defp collect(port, acc, deadline, timeout) do
    left = max(deadline - System.monotonic_time(:millisecond), 0)

    receive do
      {^port, {:data, data}} ->
        collect(port, [acc, data], deadline, timeout)

      {^port, {:exit_status, 0}} ->
        {:ok, acc |> IO.iodata_to_binary() |> String.trim()}

      {^port, {:exit_status, _}} ->
        {:error, acc |> IO.iodata_to_binary() |> String.trim()}
    after
      left ->
        kill(port)
        {:error, "adb didn't answer within #{div(timeout, 1000)} seconds, so it was stopped."}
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

    # Drop anything it sent before it went.
    receive do
      {^port, _} -> :ok
    after
      0 -> :ok
    end
  end

  defp timeout(kind), do: Map.get(Apps.config(:adb_timeouts) || %{}, kind, @timeouts[kind])

  defp reach_timeout, do: Apps.config(:adb_reach_timeout) || @reach_timeout

  # adb from config or ADB, else on the PATH, else in the Android SDK.
  defp adb do
    sdk_adbs =
      for home <-
            [System.get_env("ANDROID_HOME"), System.get_env("ANDROID_SDK_ROOT")] ++
              [Path.expand("~/Library/Android/sdk"), Path.expand("~/Android/Sdk")],
          home,
          do: Path.join([home, "platform-tools", "adb"])

    [Apps.adb_path(), System.get_env("ADB")]
    |> Enum.reject(&(&1 in [nil, ""]))
    |> case do
      [adb | _] -> adb
      [] -> System.find_executable("adb") || Enum.find(sdk_adbs, &File.regular?/1)
    end
  end
end
