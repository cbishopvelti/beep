defmodule BeepWeb.DevicesPage do
  @moduledoc """
  Phones: link one with a code (`Beep.Devices.start_code/1`), shown as a QR code that the Beep
  Test app's Server settings scan (or the phone's camera, `BeepWeb.DeviceLinkController`) and as
  text to type in there, see which are signed in, and unlink one, which ends its sync at once. A phone
  can also sign in with your email and password; those show up here too. The list changes as
  phones sign in, sign out and sync, without a reload (`Beep.Devices.channel/1`); a phone signing
  in while a code is shown takes the code away and says it signed in.

  For the server's first account, from this machine or its local network, the page goes on with
  what was the Apps page (`BeepWeb.PhoneApps`): the phone app built from this checkout, and
  installing it with adb on the phones plugged into this computer or paired over Wi-Fi.
  """

  use Hologram.Page

  alias Beep.Devices

  route("/devices")

  layout(BeepWeb.MainLayout, page_title: "Phones")

  middleware(BeepWeb.RequireUser)

  def init(_params, component, server) do
    user = get_stash(server, :current_user)

    component =
      component
      |> put_state(:code, nil)
      |> put_state(:expires, nil)
      |> put_state(:confirm, nil)
      # The name of the phone that just signed in, while the code was shown.
      |> put_state(:joined, nil)
      |> put_state(:server_url, nil)
      |> put_state(:qr, nil)
      |> put_devices(user)

    {component, put_subscription(server, Devices.channel(user.id))}
  end

  def template do
    ~HOLO"""
    <h1 class="text-2xl font-semibold">Phones</h1>

    <section id="link-phone" class="mt-6 rounded-box border border-base-300 p-4">
      {%if @code}
        <p>In the Beep Test app, open Servers and tap Scan QR code. Or add this server by its address there and enter this code.</p>
        <div class="mt-4 flex flex-col items-center gap-3">
          {%if @qr}<img id="link-qr" src={@qr} alt="QR code to sign in Beep Test" width="240" height="240" class="rounded-box bg-white p-2" />{/if}
          {%if @server_url}<p id="link-server" class="font-mono text-lg">{@server_url}</p>{/if}
          <p id="link-code" class="font-mono text-3xl tracking-widest">{@code}</p>
          <p class="text-sm text-base-content/70">Works once, until {@expires} UTC.</p>
          <button id="link-done" class="btn btn-sm" $click={command: :reload}>Done</button>
        </div>
      {%else}
        {%if @joined}
          <p id="link-joined" class="alert alert-success mb-3"><span class="hero-check-circle size-5"></span> {@joined} signed in.</p>
        {/if}
        <p>Sign the Beep Test app in on your phone, so its results sync with this server.</p>
        <button id="link-start" class="btn btn-sm btn-primary mt-3" $click={command: :start}>Link a phone</button>
      {/if}
    </section>

    <section id="devices" class="mt-6">
      <h2 class="text-lg font-semibold">Signed-in phones</h2>
      {%if @devices == []}
        <p id="no-devices" class="mt-2 text-sm text-base-content/70">None yet.</p>
      {%else}
        <ul class="mt-2 divide-y divide-base-300">
          {%for phone <- @phones}
            <li class="phone py-3">
              <p class="phone-name font-medium">{phone.name}</p>
              <ul class="mt-1.5 space-y-2">
                {%for device <- phone.devices}
                  <li class="device flex items-center gap-3">
                    <div class="mr-auto min-w-0 text-sm">
                      {%if device.app}
                        <p class="device-app flex items-center gap-1.5">
                          <span class="inline-block size-2.5 shrink-0 rounded-full" style={"background-color: " <> device.color}></span>
                          <span class="device-app-name">{device.app}</span>
                          {%if device.version}<span class="device-app-version text-base-content/70">{device.version}</span>{/if}
                        </p>
                      {%else}
                        <p class="device-app device-app-unknown flex items-center gap-1.5 text-base-content/60" title="The phone didn't say which app signed in.">
                          <span class="inline-block size-2.5 shrink-0 rounded-full border border-base-content/40"></span>
                          App not known
                        </p>
                      {/if}
                      <p class="pl-4 text-base-content/70">
                        Signed in {device.inserted_at}{%if device.last_seen_at}, last synced {device.last_seen_at}{/if}
                      </p>
                    </div>
                    {%if @confirm == device.id}
                      <button class="device-unlink-confirm btn btn-xs btn-error" $click={command: :unlink, params: %{id: device.id}}>Unlink</button>
                      <button class="btn btn-xs" $click={:confirm, id: nil}>Cancel</button>
                    {%else}
                      <button class="device-unlink btn btn-xs" $click={:confirm, id: device.id}>Unlink</button>
                    {/if}
                  </li>
                {/for}
              </ul>
            </li>
          {/for}
        </ul>
      {/if}
    </section>

    <BeepWeb.PhoneApps cid="phone_apps" />

    {%if @sign_outs != []}
      <section id="sign-outs" class="mt-8">
        <h2 class="text-lg font-semibold">Signed out lately</h2>
        <p class="mt-1 text-sm text-base-content/70">A phone signed out here shows "Not signed in" and says why when it next tries to sync.</p>
        <ul class="mt-2 divide-y divide-base-300 text-sm">
          {%for s <- @sign_outs}
            <li class="sign-out py-2">
              <p class="flex items-center gap-1.5">
                <span class="inline-block size-2.5 shrink-0 rounded-full" style={"background-color: " <> s.color}></span>
                <span class="sign-out-name font-medium">{s.name}</span>
                <span class="sign-out-app text-base-content/70">{s.app}{%if s.version} {s.version}{/if}</span>
              </p>
              <p class="sign-out-how pl-4 text-base-content/70">{s.how} {s.at} UTC</p>
            </li>
          {/for}
        </ul>
      </section>
    {/if}
    """
  end

  def action(:confirm, %{id: id}, component), do: put_state(component, :confirm, id)

  # A phone signed in, out or synced, here or anywhere (`Beep.Devices.channel/1`).
  def action(:devices_changed, _params, component), do: put_command(component, :refresh)

  # The list, fresh. A phone that's new while the code is shown signed in with it, most likely:
  # the code is used, so it goes, and the page says so.
  def action(:refreshed, %{devices: devices, phones: phones, sign_outs: sign_outs}, component) do
    old = Enum.map(component.state.devices, & &1.id)
    new = Enum.reject(devices, &(&1.id in old))
    ids = Enum.map(devices, & &1.id)

    component =
      component
      |> put_state(:devices, devices)
      |> put_state(:phones, phones)
      |> put_state(:sign_outs, sign_outs)
      |> put_state(:confirm, if(component.state.confirm in ids, do: component.state.confirm))

    case {new, component.state.code} do
      {[device | _], code} when code != nil ->
        component |> put_state(:code, nil) |> put_state(:joined, device.name)

      _ ->
        component
    end
  end

  def action(:code, params, component) do
    component
    |> put_state(:joined, nil)
    |> put_state(:server_url, params.server_url)
    |> put_state(:qr, params.qr)
    |> put_state(:code, params.code)
    |> put_state(:expires, params.expires)
  end

  def action(:loaded, params, component) do
    component
    |> put_state(:code, nil)
    |> put_state(:confirm, nil)
    |> put_state(:joined, nil)
    |> put_state(:devices, params.devices)
    |> put_state(:phones, params.phones)
    |> put_state(:sign_outs, params.sign_outs)
  end

  def command(:start, _params, server) do
    {code, expires_at} = Devices.start_code(get_stash(server, :current_user))
    url = server_url(server)

    put_action(server, :code,
      code: code,
      expires: Calendar.strftime(expires_at, "%H:%M"),
      server_url: url,
      qr: qr(Devices.link_url(url, code))
    )
  end

  def command(:unlink, %{id: id}, server) do
    user = get_stash(server, :current_user)
    _ = Devices.unlink(user, id)
    put_action(server, :loaded, lists(user))
  end

  def command(:refresh, _params, server) do
    put_action(server, :refreshed, lists(get_stash(server, :current_user)))
  end

  def command(:reload, _params, server) do
    put_action(server, :loaded, lists(get_stash(server, :current_user)))
  end

  defp put_devices(component, user) do
    lists = lists(user)

    component
    |> put_state(:devices, lists.devices)
    |> put_state(:phones, lists.phones)
    |> put_state(:sign_outs, lists.sign_outs)
  end

  # Each sign-in (`devices`), and the same grouped by phone (`phones`, `%{name:, devices:}`), for
  # the list: each app on a phone is a sign-in of its own, all with the
  # phone's model as their name. The phone that signed in last comes first.
  defp lists(user) do
    devices = devices(user)

    phones =
      devices
      |> Enum.uniq_by(& &1.name)
      |> Enum.map(fn %{name: name} ->
        %{name: name, devices: Enum.filter(devices, &(&1.name == name))}
      end)

    %{devices: devices, phones: phones, sign_outs: sign_outs(user)}
  end

  # The latest ended sign-ins: how and when, so "why is my phone signed out?" has an answer.
  defp sign_outs(user) do
    for s <- Devices.list_sign_outs(user) do
      %{
        name: s.name,
        app: Devices.app_name(s.app) || "App not known",
        color: app_color(s.app),
        version: s.app_version,
        how: if(s.how == "unlinked", do: "Unlinked here", else: "Signed out on the phone"),
        at: Calendar.strftime(s.inserted_at, "%Y-%m-%d %H:%M")
      }
    end
  end

  # Plain maps: the page's state goes to the browser.
  defp devices(user) do
    for d <- Devices.list_devices(user) do
      %{
        id: d.id,
        name: d.name,
        app: Devices.app_name(d.app),
        color: app_color(d.app),
        version: d.app_version,
        inserted_at: Calendar.strftime(d.inserted_at, "%Y-%m-%d"),
        last_seen_at: d.last_seen_at && Calendar.strftime(d.last_seen_at, "%Y-%m-%d %H:%M")
      }
    end
  end

  # Each app's colour, as its launcher icon has it.
  defp app_color("com.cbishopvelti.beep"), do: "#7C4DFF"
  defp app_color(_), do: "#9CA3AF"

  # The QR code for a code's link, as an image's `src`.
  defp qr(text) do
    svg =
      text
      |> EQRCode.encode(:m)
      |> EQRCode.svg(width: 240, background_color: "#ffffff", color: "#000000")

    "data:image/svg+xml;base64," <> Base.encode64(svg)
  end

  # The address a phone on the same Wi-Fi types: this server's, as the browser reached it, with
  # this machine's local network address for localhost.
  defp server_url(server) do
    host = Hologram.Server.get_request_header(server, "host") || "localhost"

    {name, port} =
      case String.split(host, ":") do
        [name, port] -> {name, ":" <> port}
        _ -> {host, ""}
      end

    name =
      if name in ["localhost", "127.0.0.1"] and Application.get_env(:beep, :lan_links),
        do: Beep.Net.lan_ip() || name,
        else: name

    "http://#{name}#{port}"
  end
end
