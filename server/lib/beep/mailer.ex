defmodule Beep.Mailer do
  use Swoosh.Mailer, otp_app: :beep

  import Swoosh.Email

  @doc """
  Sends a short test email to `to`, to check the server's mail settings (SMTP_HOST etc. in
  config/runtime.exs). From the running server's shell, or a release's `bin/beep rpc`:

      Beep.Mailer.send_test("you@example.com")
  """
  def send_test(to) do
    new()
    |> to(to)
    |> from(Application.get_env(:beep, :mail_from, {"Beep Test", "noreply@localhost"}))
    |> subject("Beep Test server test email")
    |> text_body(
      "This is a test email from the Beep Test server. If you can read it, it can send email.\n"
    )
    |> deliver()
  end
end
