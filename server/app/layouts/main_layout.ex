defmodule BeepWeb.MainLayout do
  @moduledoc """
  The document of the server's Hologram pages. It loads the same stylesheet as the Phoenix pages
  (Tailwind and daisyUI, from assets/css/app.css) and has the same menu (`BeepWeb.Menu`), which
  it builds from the signed-in user that `BeepWeb.RequireUser` stashed.
  """

  use Hologram.Component

  alias Hologram.UI.Runtime

  # The tab's title: "<page_title> · Beep Test", or "Beep Test".
  prop(:page_title, :string, default: nil)
  # A page wider than the usual column.
  prop(:wide, :boolean, default: false)

  state(:email, :any)
  state(:items, :list)
  state(:current, :any)
  state(:csrf_token, :string)
  state(:clawswap, :any)

  def init(_props, component, server) do
    user = get_stash(server, :current_user)
    {csrf_token, server} = log_out_token(server)

    component =
      component
      |> put_state(:email, user && user.email)
      |> put_state(:items, BeepWeb.Menu.items())
      |> put_state(:current, BeepWeb.Menu.current(address(server)))
      |> put_state(:csrf_token, csrf_token)
      # clawswap's dev bar (priv/static/dev/clawswap.js), in dev only.
      |> put_state(:clawswap, clawswap())

    {component, server}
  end

  # The address of the page being drawn. Hologram's client asks for a page it swaps in at
  # `/hologram/page/<module>`, not at its own address.
  defp address(%{path: "/hologram/page/" <> module_name} = server) do
    Module.safe_concat([module_name]).__route__()
  rescue
    _ -> server.path
  end

  defp address(server), do: server.path

  # The log-out form's CSRF token, made from the session's CSRF state (and that state kept in the
  # session when it's new), so the form posts to Phoenix's /users/log-out like its own pages'.
  defp log_out_token(server) do
    state = get_session(server, "_csrf_token")
    {token, new_state} = BeepWeb.Menu.csrf_token(state)

    if new_state == state,
      do: {token, server},
      else: {token, put_session(server, "_csrf_token", new_state)}
  end

  defp clawswap do
    case Application.get_env(:beep, :clawswap) do
      url when is_binary(url) and url != "" -> url
      _ -> nil
    end
  end

  def column_class(true), do: "mx-auto max-w-6xl"
  def column_class(false), do: "mx-auto max-w-3xl"

  def link_class(item, current), do: BeepWeb.Menu.link_class(item, current)

  def template do
    ~HOLO"""
    <!DOCTYPE html>
    <html lang="en">
      <head>
        <meta charset="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <title>{if(@page_title, do: "#{@page_title} · Beep Test", else: "Beep Test")}</title>
        <link rel="icon" href="/images/logo.png" type="image/png" />
        <link rel="stylesheet" href="/assets/css/app.css" />
        {%if @clawswap}
          <script src="/dev/clawswap.js" data-clawswap={@clawswap} defer></script>
        {/if}
        <Runtime />
        <!--
          A command from a tab whose sign-in has ended is turned away (401, BeepWeb.RequireUser;
          403 when its CSRF token went with the session): what was just done wasn't saved, so the
          page reloads, which goes to log in and back here.
        -->
        <script>
          window.addEventListener("unhandledrejection", (event) => \{
            const message = event.reason && event.reason.message;
            if (typeof message === "string" && /command failed: 40[13]/.test(message)) \{
              event.preventDefault();
              window.location.reload();
            \}
          \});
        </script>
      </head>
      <body>
        {%if @email}
          <header class="flex flex-wrap items-center gap-1 border-b border-base-300 px-4 py-2 xl:px-8">
            <a href="/" id="brand" class="mr-auto flex items-center gap-2 text-lg font-semibold text-primary">
              <img src="/images/logo.png" alt="" class="size-7" /> Beep Test
            </a>
            <nav class="flex flex-wrap items-center gap-1">
              {%for item <- @items}
                <a href={item.href} id={item.id} class={link_class(item, @current)} aria-current={@current == item.href && "page"}><span class={"#{item.icon} size-4"}></span>{item.label}</a>
              {/for}
              <form id="log-out-form" action="/users/log-out" method="post">
                <input type="hidden" name="_method" value="delete" />
                <input type="hidden" name="_csrf_token" value={@csrf_token} />
                <button type="submit" id="log-out" class="btn btn-ghost btn-sm font-normal" title={@email}>Log out</button>
              </form>
            </nav>
          </header>
        {/if}
        <main class="px-4 pt-4 pb-10 sm:px-6 lg:px-8 lg:pt-8">
          <div class={column_class(@wide)}>
            <slot />
          </div>
        </main>
      </body>
    </html>
    """
  end
end
