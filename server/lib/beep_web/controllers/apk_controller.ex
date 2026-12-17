defmodule BeepWeb.ApkController do
  @moduledoc """
  The phone app built from the checkout (`Beep.Apps.android_build/0`) to download, for the Apps
  page. Only for the server's first account, from this machine or its local network, as the page.
  """

  use BeepWeb, :controller

  def download(conn, _params) do
    with :ok <- allowed(conn),
         %{path: path} = build <- Beep.Apps.android_build() do
      name = if build.name, do: "beep-#{build.name}.apk", else: "beep.apk"

      conn
      |> put_resp_content_type("application/vnd.android.package-archive")
      |> put_resp_header("content-disposition", ~s(attachment; filename="#{name}"))
      |> send_file(200, path)
    else
      _ -> conn |> put_status(404) |> text("Not found")
    end
  end

  defp allowed(conn) do
    user = conn.assigns.current_scope && conn.assigns.current_scope.user

    if user && Beep.Accounts.first_user?(user) && BeepWeb.LocalOnly.local_request?(conn),
      do: :ok,
      else: :error
  end
end
