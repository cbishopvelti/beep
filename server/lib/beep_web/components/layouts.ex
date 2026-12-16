defmodule BeepWeb.Layouts do
  @moduledoc """
  This module holds layouts and related functionality
  used by your application.
  """
  use BeepWeb, :html

  alias BeepWeb.Menu

  # Embed all files in layouts/* within this module.
  # The default root.html.heex file contains the HTML
  # skeleton of your application, namely HTML headers
  # and other static content.
  embed_templates "layouts/*"

  @doc """
  Renders your app layout.

  This function is typically invoked from every template,
  and it often contains your application menu, sidebar,
  or similar.

  ## Examples

      <Layouts.app flash={@flash}>
        <h1>Content</h1>
      </Layouts.app>

  """
  attr :flash, :map, required: true, doc: "the map of flash messages"

  attr :current_scope, :map,
    default: nil,
    doc: "the current [scope](https://phoenix.hexdocs.pm/scopes.html)"

  attr :wide, :boolean,
    default: false,
    doc: "a wider page (the docs, with their side menu) than the column a form reads in"

  slot :inner_block, required: true

  def app(%{current_scope: %{}} = assigns) do
    # Signed in, the menu is above this, in root.html.heex (`menu/1`), as on the Hologram pages.
    ~H"""
    <main class="px-4 pt-4 pb-10 sm:px-6 lg:px-8 lg:pt-10">
      <div class={["mx-auto space-y-4", if(@wide, do: "max-w-6xl", else: "max-w-2xl")]}>
        {render_slot(@inner_block)}
      </div>
    </main>

    <.flash_group flash={@flash} />
    """
  end

  def app(assigns) do
    ~H"""
    <header class="navbar px-4 sm:px-6 lg:px-8">
      <div class="flex-1">
        <a href="/" id="brand" class="flex items-center gap-2 text-lg font-semibold">
          <img src={~p"/images/logo.png"} alt="" class="size-7" /> Beep Test
        </a>
      </div>
      <div class="flex flex-none items-center gap-2">
        <.link href={~p"/users/log-in"} id="log-in-link" class="btn btn-ghost btn-sm">Log in</.link>
        <.link href={~p"/users/register"} id="register-link" class="btn btn-ghost btn-sm">
          Register
        </.link>
        <.theme_toggle />
      </div>
    </header>

    <main class={["px-4 sm:px-6 lg:px-8", if(@wide, do: "pt-4 pb-10 lg:pt-6", else: "py-20")]}>
      <div class={["mx-auto space-y-4", if(@wide, do: "max-w-6xl", else: "max-w-2xl")]}>
        {render_slot(@inner_block)}
      </div>
    </main>

    <.flash_group flash={@flash} />
    """
  end

  @doc """
  The signed-in menu above a page: the same as `BeepWeb.MainLayout`'s, which the Hologram pages
  have, from the same `BeepWeb.Menu` list.
  """
  attr :conn, Plug.Conn, required: true
  attr :user, :map, required: true
  slot :inner_block, required: true

  def menu(assigns) do
    assigns =
      assigns
      |> assign(:current, Menu.current(assigns.conn.request_path))
      |> assign(:items, Menu.items(Beep.Accounts.first_user?(assigns.user)))

    ~H"""
    <header class="flex flex-wrap items-center gap-1 border-b border-base-300 px-4 py-2 xl:px-8">
      <a
        href="/"
        id="brand"
        class="mr-auto flex items-center gap-2 text-lg font-semibold text-primary"
      >
        <img src={~p"/images/logo.png"} alt="" class="size-7" /> Beep Test
      </a>
      <nav class="flex flex-wrap items-center gap-1">
        <a
          :for={item <- @items}
          href={item.href}
          id={item.id}
          class={Menu.link_class(item, @current)}
          aria-current={@current == item.href && "page"}
        >
          <span class={"#{item.icon} size-4"}></span>{item.label}
        </a>
        <form id="log-out-form" action={~p"/users/log-out"} method="post">
          <input type="hidden" name="_method" value="delete" />
          <input type="hidden" name="_csrf_token" value={get_csrf_token()} />
          <button
            type="submit"
            id="log-out"
            class="btn btn-ghost btn-sm font-normal"
            title={@user.email}
          >
            Log out
          </button>
        </form>
      </nav>
    </header>
    {render_slot(@inner_block)}
    """
  end

  @doc """
  Shows the flash group with standard titles and content.

  ## Examples

      <.flash_group flash={@flash} />
  """
  attr :flash, :map, required: true, doc: "the map of flash messages"
  attr :id, :string, default: "flash-group", doc: "the optional id of flash container"

  def flash_group(assigns) do
    ~H"""
    <div id={@id} aria-live="polite">
      <.flash kind={:info} flash={@flash} />
      <.flash kind={:error} flash={@flash} />

      <.flash
        id="client-error"
        kind={:error}
        title={gettext("We can't find the internet")}
        phx-disconnected={
          show(".phx-client-error #client-error")
          |> JS.remove_attribute("hidden", to: ".phx-client-error #client-error")
        }
        phx-connected={hide("#client-error") |> JS.set_attribute({"hidden", ""})}
        hidden
      >
        {gettext("Attempting to reconnect")}
        <.icon name="hero-arrow-path" class="ml-1 size-3 motion-safe:animate-spin" />
      </.flash>

      <.flash
        id="server-error"
        kind={:error}
        title={gettext("Something went wrong!")}
        phx-disconnected={
          show(".phx-server-error #server-error")
          |> JS.remove_attribute("hidden", to: ".phx-server-error #server-error")
        }
        phx-connected={hide("#server-error") |> JS.set_attribute({"hidden", ""})}
        hidden
      >
        {gettext("Attempting to reconnect")}
        <.icon name="hero-arrow-path" class="ml-1 size-3 motion-safe:animate-spin" />
      </.flash>
    </div>
    """
  end

  @doc """
  Provides dark vs light theme toggle based on themes defined in app.css.

  See <head> in root.html.heex which applies the theme before page load.
  """
  def theme_toggle(assigns) do
    ~H"""
    <div class="card relative flex flex-row items-center border-2 border-base-300 bg-base-300 rounded-full">
      <div class="absolute w-1/3 h-full rounded-full border-1 border-base-200 bg-base-100 brightness-200 left-0 [[data-theme=light]_&]:left-1/3 [[data-theme=dark]_&]:left-2/3 [[data-theme-source=system]_&]:!left-0 transition-[left]" />

      <button
        class="flex p-2 cursor-pointer w-1/3"
        phx-click={JS.dispatch("phx:set-theme")}
        data-phx-theme="system"
      >
        <.icon name="hero-computer-desktop-micro" class="size-4 opacity-75 hover:opacity-100" />
      </button>

      <button
        class="flex p-2 cursor-pointer w-1/3"
        phx-click={JS.dispatch("phx:set-theme")}
        data-phx-theme="light"
      >
        <.icon name="hero-sun-micro" class="size-4 opacity-75 hover:opacity-100" />
      </button>

      <button
        class="flex p-2 cursor-pointer w-1/3"
        phx-click={JS.dispatch("phx:set-theme")}
        data-phx-theme="dark"
      >
        <.icon name="hero-moon-micro" class="size-4 opacity-75 hover:opacity-100" />
      </button>
    </div>
    """
  end
end
