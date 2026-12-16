defmodule BeepWeb.UserSessionHTML do
  use BeepWeb, :html

  embed_templates "user_session_html/*"

  defp local_mail_adapter? do
    Application.get_env(:beep, Beep.Mailer)[:adapter] == Swoosh.Adapters.Local
  end
end
