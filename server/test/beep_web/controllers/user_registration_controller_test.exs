defmodule BeepWeb.UserRegistrationControllerTest do
  # Not async: one test opens registration (app config).
  use BeepWeb.ConnCase, async: false

  import Beep.AccountsFixtures

  describe "GET /users/register" do
    test "renders registration page", %{conn: conn} do
      conn = get(conn, ~p"/users/register")
      response = html_response(conn, 200)
      assert response =~ "Register"
      assert response =~ ~p"/users/log-in"
      assert response =~ ~p"/users/register"
    end

    test "redirects if already logged in", %{conn: conn} do
      conn = conn |> log_in_user(user_fixture()) |> get(~p"/users/register")

      assert redirected_to(conn) == ~p"/"
    end
  end

  describe "POST /users/register" do
    test "creates the first account with a password, signed in", %{conn: conn} do
      email = unique_user_email()

      conn =
        post(conn, ~p"/users/register", %{
          "user" => %{"email" => email, "password" => valid_user_password()}
        })

      assert get_session(conn, :user_token)
      assert redirected_to(conn) == "/"
      assert Beep.Accounts.get_user_by_email_and_password(email, valid_user_password())
    end

    test "is closed once there's an account, unless the server opens it", %{conn: conn} do
      user_fixture()

      conn = get(conn, ~p"/users/register")
      assert html_response(conn, 200) =~ ~s(id="registration-closed")

      email = unique_user_email()

      conn =
        post(build_conn(), ~p"/users/register", %{
          "user" => %{"email" => email, "password" => valid_user_password()}
        })

      assert redirected_to(conn) == ~p"/users/log-in"
      refute Beep.Accounts.get_user_by_email(email)

      Application.put_env(:beep, :open_registration, true)
      on_exit(fn -> Application.delete_env(:beep, :open_registration) end)

      conn =
        post(build_conn(), ~p"/users/register", %{
          "user" => %{"email" => email, "password" => valid_user_password()}
        })

      assert redirected_to(conn) == "/"
    end

    test "render errors for invalid data", %{conn: conn} do
      conn =
        post(conn, ~p"/users/register", %{
          "user" => %{"email" => "with spaces"}
        })

      response = html_response(conn, 200)
      assert response =~ "Register"
      assert response =~ "must have the @ sign and no spaces"
    end
  end
end
