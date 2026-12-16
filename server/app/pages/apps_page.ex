defmodule BeepWeb.AppsPage do
  @moduledoc """
  The phone app's versions, and the phones adb sees on this machine.

  - **Versions** (`Beep.Apks`): build one from a branch of the beep repo here
    (`Beep.Apks.Builder`, Gradle's output shown as it comes), or upload an APK
    (`BeepWeb.ApkController`); each has its build time (from its versionCode), branch and commit,
    the watch app it carries, Download, and Delete.
  - **Phones** (`Beep.Apps.Adb`, as blink's Apps page): each phone adb sees, plugged in or over
    wireless debugging, with the build it has (and which version here that is), whether a newer
    one is here, and Install for the newest; each version has Install on each phone too. An older
    build than the phone's is never forced on it: that would mean uninstalling, which deletes the
    phone's results. Below, pairing and connecting a phone over Wi-Fi.

  Both run commands on this machine, so the page is only for the server's first account
  (`Beep.Accounts.first_user?/1`), and only from this machine or its local network
  (`allowed?/1`).
  """

  use Hologram.Page

  alias Beep.Apks
  alias Beep.Apks.Builder
  alias Beep.Apps.Adb

  route("/apps")

  layout(BeepWeb.MainLayout, wide: true)

  middleware(BeepWeb.RequireUser)

  # How many times the page asks for the phone that scans its QR code (each looks for about 8
  # seconds) before it stops: about 3 minutes.
  @qr_rounds 22

  def init(_params, component, server) do
    allowed = allowed?(server)
    {csrf_token, server} = csrf_token(server)

    component =
      component
      |> put_state(:allowed, allowed)
      |> put_state(:csrf_token, csrf_token)
      |> put_state(:adb, allowed and Beep.Apps.adb_install?())
      |> put_state(versions_state())
      |> put_state(:build, build_state(if(allowed, do: Builder.status())))
      |> put_state(:branch, "main")
      |> put_state(:branches, [])
      |> put_state(:confirm_delete, nil)
      |> put_state(:flash, get_stash(server, :flash))
      # adb can take seconds to list the phones (starting its server, asking each which build it
      # has), so the page shows first and asks for them after (:loaded).
      |> put_state(:busy, if(allowed, do: "Looking for phones…"))
      |> put_state(:result, nil)
      |> put_state(queue: [], pending: [], earlier: [], running_title: nil)
      |> put_state(:qr, nil)
      |> put_state(devices: if(allowed, do: nil, else: []), devices_error: nil)
      |> put_state(last_addresses(allowed))
      |> put_action(:loaded)

    if allowed,
      do: {component, put_subscription(server, Apks.channel())},
      else: component
  end

  def template do
    ~HOLO"""
    <h1 class="text-2xl font-semibold">Apps</h1>
    {%if !@allowed}
      <p id="apps-not-allowed" class="mt-4 text-base-content/70">This page builds the phone app and installs it with adb on the computer running this server, so it's only for the server's first account, from this computer or its local network.</p>
    {%else}
    <p class="mt-2 text-base-content/70">The phone app's versions, built here from a branch or uploaded, and the phones adb sees on this computer.</p>
    {%if @flash["info"]}<p id="flash-info" class="alert alert-info mt-4">{@flash["info"]}</p>{/if}
    {%if @flash["error"]}<p id="flash-error" class="alert alert-error mt-4">{@flash["error"]}</p>{/if}

    <section id="phones" class="mt-6 rounded-box border border-base-300 p-4">
      <div class="flex items-center gap-2">
        <h2 class="text-lg font-semibold">Phones</h2>
        <button id="adb-refresh" class="btn btn-xs" disabled={@busy} $click={:run, op: "devices", label: "Looking for phones…"}>Refresh</button>
      </div>
      {%if !@adb}
        <p id="adb-off" class="mt-2 text-sm text-base-content/70">adb is turned off on this server (BEEP_ADB=0).</p>
      {%else}{%if @devices_error}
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
                  {%if device.newest}
                    <button class="btn btn-xs btn-primary adb-install" disabled={Enum.member?(@pending, "install:" <> device.serial)} $click={:run, op: "install", serial: device.serial, version: device.newest, label: "Installing on #{device.model}…", title: "#{device.newest_label} on #{device.model}"}>{device.button}</button>
                  {/if}
                  <span class="adb-version text-sm text-base-content/70">{device.installed}</span>
                  {%if device.update}<span class={"adb-update text-sm #{device.update_class}"}>{device.update}</span>{/if}
                </div>
              {/if}
            </li>
          {/for}
        </ul>
      {/if}{/if}{/if}{/if}

      {%if @adb}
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
                      <p id="adb-qr-waiting">Waiting for the phone to scan it. It pairs by itself, then shows up under Phones.</p>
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
      {/if}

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

    <section id="build" class="mt-6 rounded-box border border-base-300 p-4">
      <h2 class="text-lg font-semibold">Build a version</h2>
      <p class="mt-1 text-sm text-base-content/70">Fetches the branch from GitHub and builds the phone app from it on this computer with Gradle (for arm64 phones). The first build takes several minutes; later ones reuse what it built.</p>
      <form id="build-form" class="mt-3 flex flex-wrap items-center gap-2" $submit="build">
        <input id="build-branch" name="branch" class="input input-sm w-72" list="build-branches" value={@branch} $change="branch_typed" autocomplete="off" />
        <datalist id="build-branches">
          {%for b <- @branches}<option value={b}></option>{/for}
        </datalist>
        <button id="build-start" type="submit" class="btn btn-sm btn-primary" disabled={@build.building != nil}>Build</button>
        <button id="build-branches-load" type="button" class="btn btn-sm btn-ghost" $click={command: :branches}>List branches</button>
      </form>
      {%if @build.building}
        <p id="build-step" class="mt-3 text-sm font-medium">Building {@build.building}: {@build.step}…</p>
        <pre id="build-lines" class="mt-2 max-h-72 overflow-auto rounded-box bg-base-200 p-2 text-xs">{@build.lines}</pre>
      {/if}
      {%if @build.last}
        <p id="build-last" class={"mt-3 whitespace-pre-wrap text-sm #{@build.last_class}"}>{@build.last_text}</p>
      {/if}
      {%if @build.error}<p id="build-error" class="mt-3 text-sm text-error">{@build.error}</p>{/if}

      <h3 class="mt-6 font-semibold">Or upload an APK</h3>
      <form id="upload-form" class="mt-2 flex flex-wrap items-center gap-2" action="/apks/upload" method="post" enctype="multipart/form-data">
        <input type="hidden" name="_csrf_token" value={@csrf_token} />
        <input id="upload-file" type="file" name="apk" accept=".apk" class="file-input file-input-sm" />
        <input name="note" class="input input-sm w-64" placeholder="What it is (optional)" autocomplete="off" />
        <button id="upload-start" type="submit" class="btn btn-sm">Upload</button>
      </form>
    </section>

    <section id="versions" class="mt-6 rounded-box border border-base-300 p-4">
      <h2 class="text-lg font-semibold">Versions</h2>
      {%if @versions == []}
        <p id="no-versions" class="mt-2 text-sm text-base-content/70">None yet: build one above.</p>
      {%else}
        <ul class="mt-2 divide-y divide-base-300">
          {%for v <- @versions}
            <li class="version py-3" id={"version-" <> v.id}>
              <div class="flex flex-wrap items-center gap-2">
                <span class="version-built font-medium">{v.label}</span>
                {%if v.newest}<span class="badge badge-sm badge-primary">Newest</span>{/if}
                {%if v.watch}<span class="version-watch badge badge-sm badge-outline">Watch app {v.watch}</span>{/if}
                <span class="text-sm text-base-content/70">{v.size}</span>
                <a class="version-download btn btn-xs btn-ghost ml-auto" href={"/apks/" <> v.id <> "/beep.apk"}>Download</a>
                {%if @confirm_delete == v.id}
                  <button class="version-delete-confirm btn btn-xs btn-error" $click={command: :delete, params: %{id: v.id}}>Delete</button>
                  <button class="btn btn-xs" $click={:confirm_delete, id: nil}>Cancel</button>
                {%else}
                  <button class="version-delete btn btn-xs btn-ghost" $click={:confirm_delete, id: v.id}>Delete</button>
                {/if}
              </div>
              <p class="version-source mt-1 text-sm text-base-content/70">{v.source}</p>
              {%if @devices != nil}
                <div class="mt-2 flex flex-wrap gap-2">
                  {%for device <- @devices}
                    {%if device.state == "device"}
                      <button class="version-install btn btn-xs" disabled={Enum.member?(@pending, "install:" <> device.serial)} $click={:run, op: "install", serial: device.serial, version: v.id, label: "Installing on #{device.model}…", title: "#{v.label} on #{device.model}"}>Install on {device.model}</button>
                    {/if}
                  {/for}
                </div>
              {/if}
            </li>
          {/for}
        </ul>
      {/if}
    </section>
    {/if}
    """
  end

  ## Actions

  def action(:loaded, _params, component) do
    if component.state.adb,
      do: put_command(component, :adb, op: "devices"),
      else: put_state(component, :busy, nil)
  end

  def action(:branch_typed, params, component),
    do: put_state(component, :branch, params.event.value)

  def action(:build, params, component) do
    branch = field(params.event, :branch)

    component
    |> put_state(:branch, branch)
    |> put_command(:build, branch: branch)
  end

  def action(:branches, params, component), do: put_state(component, :branches, params.branches)

  def action(:build_started, params, component),
    do: put_state(component, :build, params.build)

  # A version added or deleted, or a build's progress (Beep.Apks.changed/1, broadcast).
  def action(:apks_changed, params, component) do
    component =
      case params do
        %{build: build} -> put_state(component, :build, build_state(build))
        _ -> component
      end

    put_command(component, :versions)
  end

  def action(:versions, params, component) do
    component
    |> put_state(params.versions_state)
    |> put_state(:devices, with_versions(component.state.devices, params.phone_lines))
  end

  def action(:confirm_delete, %{id: id}, component), do: put_state(component, :confirm_delete, id)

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

  # The phones with the lines worked out on the server for each (`phone_lines/2`), by serial.
  defp with_versions(nil, _lines), do: nil

  defp with_versions(devices, lines),
    do: Enum.map(devices, fn d -> Map.merge(d, Map.get(lines, d.serial, %{})) end)

  ## Commands

  def command(op, params, server)
      when op in [:build, :branches, :versions, :delete, :adb_qr_new, :adb_qr_wait, :adb] do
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

  defp allowed_command(:build, params, server) do
    case Builder.start(params.branch) do
      :ok ->
        put_action(server, :build_started, build: build_state(Builder.status()))

      {:error, message} ->
        put_action(server, :build_started,
          build: Map.put(build_state(Builder.status()), :error, message)
        )
    end
  end

  defp allowed_command(:branches, _params, server) do
    case Builder.branches() do
      {:ok, names} -> put_action(server, :branches, branches: names)
      {:error, _} -> put_action(server, :branches, branches: [])
    end
  end

  defp allowed_command(:versions, _params, server) do
    versions = Apks.list()

    put_action(server, :versions,
      versions_state: versions_state(versions),
      phone_lines: installed_lines(versions)
    )
  end

  defp allowed_command(:delete, %{id: id}, server) do
    _ = Apks.delete(id)
    allowed_command(:versions, %{}, server)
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
          "install" -> install(params.serial, params.version)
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

  defp install(serial, version_id) do
    case Apks.apk_path(version_id) do
      nil -> {:error, "That version isn't here any more."}
      path -> Adb.install(serial, path)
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

  defp csrf_token(server) do
    state = get_session(server, "_csrf_token")
    {token, new_state} = BeepWeb.Menu.csrf_token(state)

    if new_state == state,
      do: {token, server},
      else: {token, put_session(server, "_csrf_token", new_state)}
  end

  defp versions_state(versions \\ Apks.list()) do
    newest = List.first(versions)

    [
      versions:
        for v <- versions do
          %{
            id: v.id,
            label: version_label(v),
            newest: newest != nil and v.id == newest.id,
            watch: v.watch,
            size: size(v.size),
            source: source(v)
          }
        end
    ]
  end

  @doc "A version as the page names it: when it was built, \"Build of 16 Dec 2026, 09:30\"."
  def version_label(%{code: code} = v) do
    case Beep.Apps.built_at(code) do
      nil when is_integer(v.added) -> "Uploaded " <> local_time(DateTime.from_unix!(v.added))
      nil -> "Uploaded APK"
      at -> "Build of " <> local_time(at)
    end
  end

  defp source(%{source: "upload"} = v) do
    ["Uploaded", v.subject && "“#{v.subject}”", v.name && "version #{v.name}"]
    |> Enum.filter(& &1)
    |> Enum.join(", ")
  end

  defp source(v) do
    "#{v.ref} @ #{String.slice(v.commit || "", 0, 7)}" <>
      if(v.subject, do: ": #{v.subject}", else: "")
  end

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

  # What the page shows of a build: what's running and its last lines, and how the last one went.
  defp build_state(nil), do: %{building: nil, step: nil, lines: "", last: nil, error: nil}

  defp build_state(status) do
    last = status.last

    %{
      building: status.building,
      step: status.step,
      lines: Enum.join(status.lines, "\n"),
      last: last != nil,
      last_text: last && last_text(last),
      last_class: if(last && last.ok, do: "text-success", else: "text-error"),
      error: nil
    }
  end

  defp last_text(%{ok: true} = last), do: "Built #{last.ref}: it's at the top of Versions."
  defp last_text(last), do: "Building #{last.ref} failed. " <> last.message

  defp devices_state(versions \\ Apks.list()) do
    if Beep.Apps.adb_install?() do
      case Adb.devices() do
        {:ok, devices} ->
          lines = installed_lines(versions, devices)
          [devices: with_versions(devices, lines), devices_error: nil]

        {:error, message} ->
          [devices: [], devices_error: message]
      end
    else
      [devices: [], devices_error: nil]
    end
  rescue
    e -> [devices: [], devices_error: Exception.message(e)]
  end

  # For each phone ready for adb, by serial: which build it has, whether a newer one is here, and
  # its Install button (for the newest version).
  defp installed_lines(versions, devices \\ nil) do
    devices =
      devices ||
        case Adb.devices() do
          {:ok, devices} -> devices
          _ -> []
        end

    for %{state: "device", serial: serial} <- devices, into: %{} do
      {serial, phone_line(Adb.installed_version(serial), versions)}
    end
  rescue
    _ -> %{}
  end

  @doc """
  A phone's line on the page, from what adb says it has (`Beep.Apps.Adb.installed_version/1`'s
  answer) and the versions here (newest first): `%{installed, update, update_class, newest,
  newest_label, button}`, `newest` being the id of the version its Install button puts on it.
  """
  def phone_line(installed, versions) do
    newest = List.first(versions)

    {text, code} =
      case installed do
        {:ok, nil} ->
          {"Beep Test isn't installed", nil}

        {:ok, %{code: code}} ->
          case Apks.by_code(versions, code) do
            nil ->
              built = Beep.Apps.built_at(code)
              {"Has a build of #{if built, do: local_time(built), else: "unknown date"}", code}

            v ->
              {"Has #{version_label(v)} (#{source(v)})", code}
          end

        {:error, _} ->
          {"Can't tell which build it has", nil}
      end

    {update, class, button} =
      cond do
        newest == nil ->
          {nil, nil, nil}

        code == nil ->
          {nil, nil, "Install the newest"}

        code == newest.code ->
          {"Up to date", "text-success", "Reinstall"}

        (newest.code || 0) > code ->
          {"A newer build is here", "text-warning", "Update to the newest"}

        true ->
          {"Newer than any here", "text-base-content/70", nil}
      end

    %{
      installed: text,
      update: update,
      update_class: class,
      newest: button && newest && newest.id,
      newest_label: newest && version_label(newest),
      button: button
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
