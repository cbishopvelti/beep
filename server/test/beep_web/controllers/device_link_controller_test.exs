defmodule BeepWeb.DeviceLinkControllerTest do
  use BeepWeb.ConnCase, async: true

  test "a QR code's link opens the app with the server and code, signed in or not", %{conn: conn} do
    html = conn |> get(~p"/link/ABCDEFGH") |> html_response(200)
    assert html =~ "ABCD-EFGH"

    query = URI.encode_query(code: "ABCDEFGH", server: "http://www.example.com")
    intent = "intent://link?#{query}#Intent;scheme=beep;package=com.cbishopvelti.beep;end"
    assert html =~ Phoenix.HTML.html_escape(intent) |> Phoenix.HTML.safe_to_string()

    assert html =~
             Phoenix.HTML.html_escape("beep://link?" <> query) |> Phoenix.HTML.safe_to_string()
  end
end
