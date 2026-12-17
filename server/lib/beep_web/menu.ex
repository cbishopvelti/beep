defmodule BeepWeb.Menu do
  @moduledoc """
  The menu along the top of every signed-in page, the same on the Phoenix pages
  (`BeepWeb.Layouts`) and the Hologram ones (`BeepWeb.MainLayout`). Apps is only for the server's
  first account (`Beep.Accounts.first_user?/1`): it runs adb and builds on this machine.
  """

  @doc "The menu's pages, in order: `%{href, label, icon, id}`."
  def items(admin?) do
    [
      %{href: "/", label: "Results", icon: "hero-chart-bar", id: "menu-results"},
      %{href: "/graph", label: "Graph", icon: "hero-presentation-chart-line", id: "menu-graph"},
      %{href: "/heart", label: "Heart rate", icon: "hero-heart", id: "menu-heart"},
      %{href: "/devices", label: "Phones", icon: "hero-device-phone-mobile", id: "menu-devices"},
      admin? && %{href: "/apps", label: "Apps", icon: "hero-arrow-down-tray", id: "menu-apps"},
      %{href: "/users/settings", label: "Account", icon: "hero-user-circle", id: "menu-account"}
    ]
    |> Enum.filter(& &1)
  end

  @doc "The menu item a path is under (`/results/...` is Results)."
  def current(path) do
    cond do
      path in ["/", nil] or String.starts_with?(path, "/results") -> "/"
      String.starts_with?(path, "/graph") -> "/graph"
      String.starts_with?(path, "/heart") -> "/heart"
      String.starts_with?(path, "/devices") -> "/devices"
      String.starts_with?(path, "/apps") -> "/apps"
      String.starts_with?(path, "/users/settings") -> "/users/settings"
      true -> nil
    end
  end

  @doc "A menu link's classes."
  def link_class(item, current) do
    base = "flex items-center gap-2 rounded-lg px-3 py-2 text-sm hover:bg-base-content/8"

    if item.href == current,
      do: base <> " menu-active bg-base-content/8 font-semibold",
      else: base
  end

  @doc """
  A CSRF token for the log-out form in a Hologram page, and the session's CSRF state to keep:
  Plug's CSRF functions keep their state in the process dictionary, so this runs them in a task
  of its own.
  """
  def csrf_token(session_state) do
    fn ->
      Plug.CSRFProtection.load_state(BeepWeb.Endpoint.config(:secret_key_base), session_state)
      {Plug.CSRFProtection.get_csrf_token(), Plug.CSRFProtection.dump_state()}
    end
    |> Task.async()
    |> Task.await()
  end
end
