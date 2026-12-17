defmodule BeepWeb.DeviceLinkController do
  @moduledoc """
  What a Phones page QR code opens when the phone's own camera reads it (`/link/:code`): a page
  that hands the server and code to the Beep Test app (`beep://link?...`), which signs in with
  them. The app's own scanner reads the QR code's address itself and never opens this.
  """

  use BeepWeb, :controller

  alias BeepWeb.DeviceApiController

  @package "com.cbishopvelti.beep"

  def show(conn, %{"code" => code}) do
    query = URI.encode_query(code: code, server: DeviceApiController.base_url(conn))

    render(conn, :show,
      code: shown(code),
      app_url: "beep://link?" <> query,
      intent_url: "intent://link?#{query}#Intent;scheme=beep;package=#{@package};end"
    )
  end

  # As the Phones page shows it, `KTPZ-2JKE`: the QR code's link has it without the dash.
  defp shown(code) do
    case String.upcase(code) do
      <<a::binary-size(4), b::binary-size(4)>> -> a <> "-" <> b
      other -> other
    end
  end
end
