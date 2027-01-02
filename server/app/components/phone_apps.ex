defmodule BeepWeb.PhoneApps do
  @moduledoc """
  The bottom of the Phones page (`BeepWeb.DevicesPage`) for the server's first account: the
  phone app built from this checkout, and the phones adb sees on this machine.

  - **Phone app** (`Beep.Apps.android_build/0`): the one build there is, made from the checkout
    the server runs from by `bin/ensure-android-apk`, which clawswap runs on `up` and after every
    switch and pull. It shows the build's version (`0.1.185`), when it was built, the branch and
    commit, the watch app it carries, and Download; and says so when the checkout has moved on
    since, or the last build didn't happen (`Beep.Apps.android_build_status/0`).
  - **Phones** (`Beep.Apps.Adb`, as blink's Apps page; only where adb is on,
    `Beep.Apps.adb_install?/0`: off in production unless `BEEP_ADB=1`): each phone adb sees, plugged in
    or over wireless debugging, with the version it has, whether this build is newer, and
    Install. A build older than the phone's is never forced on it: that would mean uninstalling,
    which deletes the phone's results. Below, pairing and connecting a phone over Wi-Fi.

  It runs commands on this machine, so it's only for the server's first account
  (`Beep.Accounts.first_user?/1`), and only from this machine or its local network
  (`allowed?/1`); for anyone else it draws nothing. A page's middleware doesn't cover its
  components' commands, so this has `BeepWeb.RequireUser` of its own, and each command checks
  `allowed?/1` again.
  """

  use Hologram.Component

  alias Beep.Apps
  alias Beep.Apps.Adb

  middleware(BeepWeb.RequireUser)

  state(:allowed, :boolean)
  state(:adb, :boolean)
  state(:build, :map)
  state(:busy, :any)
  state(:result, :any)
  state(:queue, :list)
  state(:pending, :list)
  state(:earlier, :list)
  state(:running_title, :any)
  state(:qr, :any)
  state(:devices, :any)
  state(:devices_error, :any)
  state(:pair_address, :string)
  state(:connect_address, :string)

  # How many times the page asks for the phone that scans its QR code (each looks for about 8
  # seconds) before it stops: about 3 minutes.
  @qr_rounds 22

  def init(_params, component, server) do
    allowed = allowed?(server)

    component
    |> put_state(:allowed, allowed)
    |> put_state(:adb, allowed and Apps.adb_install?())
    |> put_state(:build, build_state(allowed))
    # adb can take seconds to list the phones (starting its server, asking each which build it
    # has), so the page shows first and asks for them after (:loaded).
    |> put_state(:busy, if(allowed, do: "Looking for phones…"))
    |> put_state(:result, nil)
    |> put_state(queue: [], pending: [], earlier: [], running_title: nil)
    |> put_state(:qr, nil)
    |> put_state(devices: if(allowed, do: nil, else: []), devices_error: nil)
    |> put_state(last_addresses(allowed))
    |> put_action(:loaded)
  end

  def template do
    ~HOLO"""
    {%if @allowed}
    <section id="build" class="mt-8 rounded-box border border-base-300 p-4">
      <h2 class="text-lg font-semibold">Phone app</h2>
      {%if @build.present}
        <div class="mt-2 flex flex-wrap items-center gap-2">
          <span id="build-version" class="font-medium">Beep Test {@build.version}</span>
          {%if @build.watch}<span id="build-watch" class="badge badge-sm badge-outline">Watch app {@build.watch}</span>{/if}
          <span class="text-sm text-base-content/70">{@build.size}</span>
          <a id="build-download" class="btn btn-xs btn-ghost ml-auto" href="/downloads/beep.apk">Download</a>
        </div>
        <p id="build-built" class="mt-1 text-sm text-base-content/70">Built {@build.built}{%if @build.source}, from {@build.source}{/if}</p>
        {%if @build.moved}<p id="build-moved" class="mt-2 text-sm text-warning">{@build.moved}</p>{/if}
      {%else}
        <p id="build-none" class="mt-2 text-sm text-base-content/70">{@build.none}</p>
      {/if}
      {%if @build.status}<p id="build-status" class="mt-2 text-sm text-warning">{@build.status}</p>{/if}
    </section>

    {%if @adb}
    <section id="phones" class="mt-6 rounded-box border border-base-300 p-4">
      <div class="flex items-center gap-2">
        <h2 class="text-lg font-semibold">Phones</h2>
        <button id="adb-refresh" class="btn btn-xs" disabled={@busy} $click={:run, op: "devices", label: "Looking for phones…"}>Refresh</button>
      </div>
      {%if @devices_error}
        <p id="adb-devices-error" class="mt-2 text-sm text-error">{@devices_error}</p>
      {%else}{%if @devices == nil}
        <p id="adb-looking" class="mt-2 text-sm text-base-content/70">Looking for phones…</p>
      {%else}{%if @devices == []}
        <p id="adb-no-devices" class="mt-2 text-sm text-base-content/70">No phone connected. Plug one in with USB debugging on, or connect one over Wi-Fi below.</p>
      {%else}
        <ul id="adb-devices" class="mt-2 space-y-2">
          {%for device <- @devices}
            <li class="adb-device rounded-box bg-base-200 p-3">
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-medium">{device.model}</span>
                {%if device.wireless}<span class="badge badge-sm">Wi-Fi</span>{%else}<span class="badge badge-sm">USB</span>{/if}
                {%if device.state != "device"}
                  <span class="text-sm text-warning">{device.state}{%if device.state == "unauthorized"}: allow USB debugging on the phone, then Refresh{/if}</span>
                {/if}
                {%if device.wireless}
                  <button class="btn btn-xs btn-outline adb-remove ml-auto" disabled={@busy} $click={:run, op: "disconnect", serials: device.serials, label: "Removing #{device.model}…"}>Remove</button>
                {/if}
              </div>
              {%if device.state == "device"}
                <div class="mt-2 flex flex-wrap items-center gap-2">
                  {%if device.button}
                    <button class="btn btn-xs btn-primary adb-install" disabled={Enum.member?(@pending, "install:" <> device.serial)} $click={:run, op: "install", serial: device.serial, label: "Installing on #{device.model}…", title: "#{device.install_title} on #{device.model}"}>{device.button}</button>
                  {/if}
                  <span class="adb-version text-sm text-base-content/70">{device.installed}</span>
                  {%if device.update}<span class={"adb-update text-sm #{device.update_class}"}>{device.update}</span>{/if}
                </div>
              {/if}
            </li>
          {/for}
        </ul>
      {/if}{/if}{/if}

      <details id="adb-wifi" class="mt-4">
        <summary class="cursor-pointer text-sm font-medium">Connect a phone over Wi-Fi</summary>
        <ol class="mt-2 list-decimal space-y-3 pl-5 text-sm">
          <li>Put the phone on the same Wi-Fi as this computer. In Settings &gt; Developer options, turn on <strong>Wireless debugging</strong> and open it.</li>
          <li>
            Pair it, which you only do once. Tap <strong>Pair device with QR code</strong> and scan this computer's QR code with the phone:
            <div class="mt-2">
              {%if @qr}
                <div id="adb-qr" class="flex flex-wrap items-center gap-4">
                  <img src={@qr.src} width="200" height="200" alt="QR code for the phone's Pair device with QR code" class="rounded-box bg-white p-2" />
                  <div class="max-w-xs space-y-2">
                    <p id="adb-qr-waiting">Waiting for the phone to scan it. It pairs by itself, then shows up above.</p>
                    <button id="adb-qr-cancel" class="btn btn-xs btn-outline" $click="qr_cancel">Cancel</button>
                  </div>
                </div>
              {%else}
                <button id="adb-qr-start" class="btn btn-sm" disabled={@busy} $click="qr_start">Show QR code</button>
              {/if}
            </div>
            <p class="mt-3">Or tap <strong>Pair device with pairing code</strong>, and enter the IP address and port and the code it shows. The phone's IP address from last time is filled in, but the pairing port is new each time.</p>
            <form id="adb-pair" class="mt-2 flex flex-wrap gap-2" $submit="pair">
              <input name="address" class="input input-sm w-48" placeholder="192.168.1.20:37123" autocomplete="off" value={@pair_address} />
              <input name="code" class="input input-sm w-28" placeholder="Code" inputmode="numeric" autocomplete="off" />
              <button type="submit" class="btn btn-sm" disabled={@busy}>Pair</button>
            </form>
          </li>
          <li>
            After pairing, the phone usually shows up above by itself. If it doesn't, enter the IP address and port from the Wireless debugging screen, under <strong>IP address &amp; Port</strong>. It's a different port from pairing's, and it changes when wireless debugging restarts.
            <form id="adb-connect" class="mt-2 flex flex-wrap gap-2" $submit="connect">
              <input name="address" class="input input-sm w-48" placeholder="192.168.1.20:41234" autocomplete="off" value={@connect_address} />
              <button type="submit" class="btn btn-sm" disabled={@busy}>Connect</button>
            </form>
          </li>
        </ol>
      </details>

      {%for earlier <- @earlier}
        {%if Map.get(earlier, :title)}<p class="adb-result-title mt-3 text-sm font-medium">{earlier.title}</p>{/if}
        <pre class={"adb-result-earlier mt-1 whitespace-pre-wrap text-sm #{if earlier.ok do "text-success" else "text-error" end}"}>{earlier.output}</pre>
      {/for}
      {%if @busy && @devices != nil}<p id="adb-busy" class="mt-3 text-sm">{@busy}</p>{/if}
      {%for job <- @queue}
        <p class="adb-queued text-sm text-base-content/70">Next: {job.label}</p>
      {/for}
      {%if @result}
        {%if Map.get(@result, :title)}<p class="adb-result-title mt-3 text-sm font-medium">{@result.title}</p>{/if}
        <pre id="adb-result" class={"mt-1 whitespace-pre-wrap text-sm #{if @result.ok do "text-success" else "text-error" end}"}>{@result.output}</pre>
      {/if}
    </section>
    {/if}

    {/if}
    """
  end

  ## Actions

  def action(:loaded, _params, component) do
    if component.state.adb,
      do: put_command(component, :adb, op: "devices"),
      else: put_state(component, :busy, nil)
  end

  def action(:pair, params, component) do
    form = params.event

    put_action(component, :run,
      op: "pair",
      address: field(form, :address),
      code: field(form, :code),
      connect_address: component.state.connect_address,
      label: "Pairing…"
    )
  end

  def action(:connect, params, component) do
    put_action(component, :run,
      op: "connect",
      address: field(params.event, :address),
      label: "Connecting…"
    )
  end

  def action(:qr_start, _params, component) do
    component
    |> put_state(:result, nil)
    |> put_command(:adb_qr_new)
  end

  def action(:qr_show, params, component) do
    component
    |> put_state(:qr, %{name: params.name, password: params.password, src: params.src, rounds: 0})
    |> put_command(:adb_qr_wait, name: params.name, password: params.password)
  end

  # Not scanned yet: ask again, unless the QR code was cancelled, replaced, or has been up too long.
  def action(:qr_waiting, params, component) do
    case component.state.qr do
      %{name: name, rounds: rounds} = qr when name == params.name and rounds + 1 < @qr_rounds ->
        component
        |> put_state(:qr, %{qr | rounds: rounds + 1})
        |> put_command(:adb_qr_wait, name: name, password: qr.password)

      %{name: name} when name == params.name ->
        component
        |> put_state(:qr, nil)
        |> put_state(:result, %{
          ok: false,
          output: "No phone scanned the QR code in 3 minutes. Show a new one to try again."
        })

      _ ->
        component
    end
  end

  def action(:qr_done, params, component) do
    case component.state.qr do
      %{name: name} when name == params.name ->
        component
        |> put_state(:qr, nil)
        |> put_state(:result, params.result)
        |> put_state(params.devices)
        |> put_state(params.addresses)

      _ ->
        component
    end
  end

  def action(:qr_cancel, _params, component), do: put_state(component, :qr, nil)

  def action(:qr_refused, params, component),
    do: put_state(component, :result, %{ok: false, output: params.output})

  # adb runs one job at a time. An install pressed meanwhile waits its turn; the other buttons are
  # off until it's done.
  def action(:run, params, component) do
    state = component.state
    key = job_key(params)

    cond do
      state.busy == nil ->
        component
        |> put_state(:earlier, [])
        |> put_state(:pending, job_keys([params]))
        |> start(params)

      key && !Enum.member?(state.pending, key) ->
        component
        |> put_state(:queue, state.queue ++ [params])
        |> put_state(:pending, state.pending ++ [key])

      true ->
        component
    end
  end

  def action(:done, params, component) do
    result = titled(params.result, component.state.running_title)
    component = component |> put_state(params.devices) |> put_state(params.addresses)

    case component.state.queue do
      [] ->
        component
        |> put_state(:busy, nil)
        |> put_state(:pending, [])
        |> put_state(:result, result)

      [next | rest] ->
        earlier = if result, do: [result], else: []

        component
        |> put_state(:earlier, component.state.earlier ++ earlier)
        |> put_state(:queue, rest)
        |> put_state(:pending, job_keys([next | rest]))
        |> start(next)
    end
  end

  defp start(component, params) do
    component
    |> put_state(:busy, params.label)
    |> put_state(:running_title, Map.get(params, :title))
    |> put_state(:result, nil)
    |> put_command(:adb, Map.drop(params, [:label, :title]))
  end

  defp titled(nil, _title), do: nil
  defp titled(result, title), do: Map.put(result, :title, title)

  # Which install a job is, so each phone gets one install at a time; nil for the rest.
  defp job_key(%{op: "install", serial: serial}), do: "install:" <> serial
  defp job_key(_params), do: nil

  defp job_keys(jobs), do: jobs |> Enum.map(&job_key/1) |> Enum.reject(&is_nil/1)

  # A form field from $submit's event data.
  defp field(form, key), do: Map.get(form, key) || Map.get(form, Atom.to_string(key)) || ""

  ## Commands

  def command(op, params, server)
      when op in [:adb_qr_new, :adb_qr_wait, :adb] do
    if allowed?(server), do: allowed_command(op, params, server), else: server
  end

  @doc """
  Whether this request may use the page: the server's first account, from this machine or its
  local network (not through a proxy: `BeepWeb.LocalOnly`).
  """
  def allowed?(server) do
    user = get_stash(server, :current_user)
    user != nil and Beep.Accounts.first_user?(user) and BeepWeb.LocalOnly.local_request?(server)
  end

  # Only a QR code adb can look for the phone of: else why not, at once.
  defp allowed_command(:adb_qr_new, _params, server) do
    case Adb.can_pair_by_qr() do
      :ok -> qr_show(server)
      {:error, output} -> put_action(server, :qr_refused, output: output)
    end
  end

  # Looks for the phone for a few seconds, and answers :qr_waiting if it isn't there yet, so the
  # page asks again (and can be cancelled in between).
  defp allowed_command(:adb_qr_wait, params, server) do
    before = phones()

    result =
      try do
        Adb.pair_qr(params.name, params.password)
      rescue
        e -> {:error, Exception.message(e)}
      end

    case result do
      :waiting ->
        put_action(server, :qr_waiting, name: params.name)

      {ok, output} ->
        # adb connects to a phone it has just paired by itself: give it a moment to.
        if ok == :ok, do: wait_for_new_phone(before)

        put_action(server, :qr_done,
          name: params.name,
          result: %{ok: ok == :ok, output: output},
          devices: devices_state(),
          addresses: last_addresses()
        )
    end
  end

  defp allowed_command(:adb, params, server) do
    # Whatever happens, answer with :done, or the page stays busy with its buttons off.
    result =
      try do
        case params.op do
          "devices" -> nil
          "install" -> install(params.serial)
          "pair" -> Adb.pair(params.address, params.code)
          "connect" -> Adb.connect(params.address)
          "disconnect" -> Adb.disconnect(params.serials)
        end
      rescue
        e -> {:error, Exception.message(e)}
      end

    result =
      case result do
        nil -> nil
        {:ok, output} -> %{ok: true, output: output}
        {:error, output} -> %{ok: false, output: output}
      end

    put_action(server, :done,
      result: result,
      devices: devices_state(),
      addresses: addresses_after(params)
    )
  end

  defp install(serial) do
    case Apps.android_build() do
      nil -> {:error, "The phone app's build isn't here any more."}
      %{path: path} -> Adb.install(serial, path)
    end
  end

  defp qr_show(server) do
    qr = Adb.qr_pairing()

    svg =
      qr.text
      |> EQRCode.encode(:m)
      |> EQRCode.svg(width: 200, background_color: "#ffffff", color: "#000000")

    put_action(server, :qr_show,
      name: qr.name,
      password: qr.password,
      src: "data:image/svg+xml;base64," <> Base.encode64(svg)
    )
  end

  defp phones do
    case Adb.devices() do
      {:ok, devices} -> Enum.map(devices, & &1.serial)
      _ -> []
    end
  end

  defp wait_for_new_phone(before, tries \\ 6) do
    if tries > 0 and phones() -- before == [] do
      Process.sleep(1_000)
      wait_for_new_phone(before, tries - 1)
    end
  end

  ## State, worked out here: the template runs in the browser too

  # What the page shows of the checkout's build (`Beep.Apps.android_build/0`), and of how the
  # last run of bin/ensure-android-apk went when that needs saying.
  defp build_state(allowed \\ true)

  defp build_state(false),
    do: %{present: false, none: "", status: nil}

  defp build_state(true) do
    status = Apps.android_build_status()

    case Apps.android_build() do
      nil ->
        %{present: false, none: no_build(), status: status}

      build ->
        %{
          present: true,
          version: build.name || "(version unknown)",
          built: local_time(build.built),
          watch: build.watch,
          size: size(build.size),
          source: source(build),
          moved: moved(build, Apps.checkout_head()),
          status: status
        }
    end
  end

  defp no_build do
    if Apps.checkout(),
      do:
        "There's no build of the phone app here yet. clawswap builds it from this checkout on up and whenever you switch or pull (bin/ensure-android-apk).",
      else: "This server has no beep checkout to offer the phone app from (BEEP_REPO)."
  end

  @doc """
  What a build was made from, as the page says it: "main @ 1a2b3c4: Results sync", with
  ", with changes not committed" after the commit when there were some. Nil when nothing says
  (an APK Gradle built by hand).
  """
  def source(%{commit: nil}), do: nil

  def source(build) do
    (build.branch || "a detached HEAD") <>
      " @ " <>
      short(build.commit) <>
      if(build.dirty, do: ", with changes not committed", else: "") <>
      if(build.subject, do: ": #{build.subject}", else: "")
  end

  @doc """
  What to say when the checkout is at another commit than the build was made from (`head` is
  `Beep.Apps.checkout_head/0`'s), or nil when it's the same or can't be told.
  """
  def moved(%{commit: built}, %{commit: now} = head)
      when is_binary(built) and is_binary(now) and built != now do
    "The checkout has moved on since, to #{head.branch || "a detached HEAD"} @ #{short(now)}. " <>
      "clawswap rebuilds the app on up and whenever you switch or pull, if it changed; " <>
      "bin/ensure-android-apk does it now."
  end

  def moved(_build, _head), do: nil

  defp short(commit), do: String.slice(commit, 0, 7)

  defp size(nil), do: ""
  defp size(bytes), do: "#{Float.round(bytes / 1_048_576, 1)} MB"

  # In this computer's time zone (the server runs on it): "16 Dec 2026, 09:30".
  defp local_time(%DateTime{} = at) do
    {{y, mo, d}, {h, mi, _}} =
      at |> DateTime.to_unix() |> :calendar.system_time_to_local_time(:second)

    month = Enum.at(~w(Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec), mo - 1)
    "#{d} #{month} #{y}, #{pad(h)}:#{pad(mi)}"
  end

  defp pad(n), do: n |> Integer.to_string() |> String.pad_leading(2, "0")

  # The phones adb sees, each with its line (`phone_line/2`), and the build as it is now: both
  # read again whenever the page asks adb for anything (Refresh too).
  defp devices_state do
    build = Apps.android_build()
    state = [build: build_state()]

    if Apps.adb_install?() do
      case Adb.devices() do
        {:ok, devices} ->
          state ++ [devices: Enum.map(devices, &with_line(&1, build)), devices_error: nil]

        {:error, message} ->
          state ++ [devices: [], devices_error: message]
      end
    else
      state ++ [devices: [], devices_error: nil]
    end
  rescue
    e -> [devices: [], devices_error: Exception.message(e)]
  end

  # A phone ready for adb, with which build it has and its Install button.
  defp with_line(%{state: "device", serial: serial} = device, build),
    do: Map.merge(device, phone_line(Adb.installed_version(serial), build))

  defp with_line(device, _build), do: device

  @doc """
  A phone's line on the page, from what adb says it has (`Beep.Apps.Adb.installed_version/1`'s
  answer) and the checkout's build (`Beep.Apps.android_build/0`'s, or nil): `%{installed, update,
  update_class, button, install_title}`. `button` is nil when there's nothing to install or the
  phone's build is newer, which is never gone back from.
  """
  def phone_line(installed, build) do
    {text, code} =
      case installed do
        {:ok, nil} ->
          {"Beep Test isn't installed", nil}

        {:ok, %{code: code} = has} ->
          built = Apps.built_at(code)

          {"Has #{has[:name] || "a build"}" <>
             if(built, do: ", built #{local_time(built)}", else: ""), code}

        {:error, _} ->
          {"Can't tell which build it has", nil}
      end

    name = build && (build.name || "this build")

    {update, class, button} =
      cond do
        build == nil ->
          {nil, nil, nil}

        code == nil ->
          {nil, nil, "Install #{name}"}

        build.code == nil ->
          {nil, nil, "Install #{name}"}

        code == build.code ->
          {"Up to date", "text-success", "Reinstall"}

        build.code > code ->
          {"This checkout's build is newer", "text-warning", "Update to #{name}"}

        true ->
          {"Newer than this checkout's build", "text-base-content/70", nil}
      end

    %{
      installed: text,
      update: update,
      update_class: class,
      button: button,
      install_title: build && "Beep Test #{name}"
    }
  end

  # The addresses from the last pairing and connection that worked. Pairing's port is new every
  # time, so only its IP comes back; Connect's port lasts until wireless debugging restarts.
  defp last_addresses(adb \\ true) do
    last = if adb, do: Adb.last_addresses(), else: %{pair: nil, connect: nil}
    pair_host = Adb.host(last.pair)

    [
      pair_address: if(pair_host, do: pair_host <> ":", else: ""),
      connect_address: last.connect || if(pair_host, do: pair_host <> ":", else: "")
    ]
  end

  # What the forms show after a try: what was typed, for another go. After a pairing, Connect
  # starts off with the same phone's IP if it had nothing.
  defp addresses_after(%{op: "pair"} = params) do
    address = String.trim(params.address || "")
    connect = params[:connect_address] || ""
    host = Adb.host(address)

    [
      pair_address: address,
      connect_address: if(connect == "" and host not in [nil, ""], do: host <> ":", else: connect)
    ]
  end

  defp addresses_after(%{op: "connect"} = params),
    do: [connect_address: String.trim(params.address || "")]

  defp addresses_after(_params), do: []
end
