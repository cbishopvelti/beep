defmodule BeepWeb.Router do
  use BeepWeb, :router

  import BeepWeb.UserAuth

  pipeline :browser do
    plug :accepts, ["html"]
    plug :fetch_session
    plug :fetch_live_flash
    plug :put_root_layout, html: {BeepWeb.Layouts, :root}
    plug :protect_from_forgery
    plug :put_secure_browser_headers
    plug :fetch_current_scope_for_user
  end

  pipeline :api do
    plug :accepts, ["json"]
  end

  # The phone's API: signing in (Beep.Devices) and sync tokens.
  scope "/api/devices", BeepWeb do
    pipe_through :api

    post "/code", DeviceApiController, :code
    post "/password", DeviceApiController, :password
    post "/token", DeviceApiController, :token
    post "/sign-out", DeviceApiController, :sign_out
    post "/apk", DeviceApiController, :apk
  end

  # What a Phones page QR code opens when the phone's camera reads it, signed in or not.
  scope "/", BeepWeb do
    pipe_through :browser

    get "/link/:code", DeviceLinkController, :show
  end

  # The phone app built from the checkout (Beep.Apps), for the signed-in first account.
  scope "/", BeepWeb do
    pipe_through [:browser, :require_authenticated_user]

    get "/downloads/beep.apk", ApkController, :download
    # The Apps page is the bottom of Phones now.
    get "/apps", ApkController, :apps
  end

  # Enable the Swoosh mailbox preview in development
  if Application.compile_env(:beep, :dev_routes) do
    # Not from other machines: the mailbox has everyone's sign-in links.
    pipeline :local_only do
      plug BeepWeb.LocalOnly
    end

    scope "/dev" do
      pipe_through [:local_only, :browser]

      forward "/mailbox", Plug.Swoosh.MailboxPreview
    end
  end

  ## Authentication routes

  scope "/", BeepWeb do
    pipe_through [:browser, :redirect_if_user_is_authenticated]

    get "/users/register", UserRegistrationController, :new
    post "/users/register", UserRegistrationController, :create
  end

  scope "/", BeepWeb do
    pipe_through [:browser, :require_authenticated_user]

    get "/users/resume", UserSessionController, :resume
    get "/users/settings", UserSettingsController, :edit
    put "/users/settings", UserSettingsController, :update
    get "/users/settings/confirm-email/:token", UserSettingsController, :confirm_email
  end

  scope "/", BeepWeb do
    pipe_through [:browser]

    get "/users/log-in", UserSessionController, :new
    get "/users/log-in/:token", UserSessionController, :confirm
    post "/users/log-in", UserSessionController, :create
    delete "/users/log-out", UserSessionController, :delete
  end
end
