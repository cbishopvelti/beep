defmodule BeepWeb.RequireUser do
  @moduledoc """
  Hologram middleware for pages that need a signed-in user.

  Sign-in is Phoenix's (`mix phx.gen.auth`, `BeepWeb.UserAuth`), which keeps the session token in
  the session as `:user_token`. This reads it, tells Hologram who the user is (`put_user_id/2`, for
  its back/forward check and realtime channels) and stashes the user under `:current_user`, and
  Phoenix's flash under `:flash`.

  With no valid token it sends the browser to `/users/resume`, a Phoenix route that also
  restores a session from the remember-me cookie and comes back here, or else goes to log in. A
  command is answered 401 instead (`BeepWeb.MainLayout` reloads the page for it).
  """

  use Hologram.Middleware

  alias Beep.Accounts

  # Where Hologram's client sends commands.
  @command_path "/hologram/command"

  @impl Hologram.Middleware
  def call(server, _opts) do
    with token when is_binary(token) <- get_session(server, :user_token),
         {user, _inserted_at} <- Accounts.get_user_by_session_token(token) do
      server
      |> put_user_id(user.id)
      |> put_stash(:current_user, user)
      # Flash from a Phoenix redirect here (after logging in, say): shown once, by the page.
      |> put_stash(:flash, get_session(server, "phoenix_flash") || %{})
      |> delete_session("phoenix_flash")
    else
      # A command (a save, a tick) from a tab whose sign-in has ended: its fetch would follow a
      # redirect to the log-in page and fail without a word. A 401 instead, which the layout's
      # script answers by reloading the page, so you're sent to log in and back.
      _ when server.path == @command_path ->
        server
        |> delete_user_id()
        |> put_status(401)

      _ ->
        server
        |> delete_user_id()
        |> put_redirect("/users/resume?" <> URI.encode_query(return_to: return_to(server)))
    end
  end

  defp return_to(%{path: path, raw_query: query}) when query in [nil, ""], do: path
  defp return_to(%{path: path, raw_query: query}), do: path <> "?" <> query
end
