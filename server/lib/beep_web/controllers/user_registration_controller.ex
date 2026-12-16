defmodule BeepWeb.UserRegistrationController do
  @moduledoc """
  Registering an account, with an email and a password, signed in at once. Only while
  `Beep.Accounts.registration_open?/0`: the server's first account always, others only when
  whoever runs it opens registration (`BEEP_OPEN_REGISTRATION=1`).
  """
  use BeepWeb, :controller

  alias Beep.Accounts
  alias Beep.Accounts.User
  alias BeepWeb.UserAuth

  def new(conn, _params) do
    changeset = Accounts.change_user_email(%User{})
    render(conn, :new, changeset: changeset, open: Accounts.registration_open?())
  end

  def create(conn, %{"user" => user_params}) do
    if Accounts.registration_open?() do
      case Accounts.register_user_with_password(user_params) do
        {:ok, user} ->
          conn
          |> put_flash(:info, "Account created. Welcome!")
          |> UserAuth.log_in_user(user, %{"remember_me" => "true"})

        {:error, %Ecto.Changeset{} = changeset} ->
          render(conn, :new, changeset: changeset, open: true)
      end
    else
      conn
      |> put_flash(:error, "This server isn't taking new accounts.")
      |> redirect(to: ~p"/users/log-in")
    end
  end
end
