defmodule BeepWeb.LinkBaseTest do
  use ExUnit.Case, async: true

  alias BeepWeb.LinkBase

  defp page_base(headers), do: LinkBase.page_base(&headers[&1])

  test "a page's address is the one the browser reached, https behind a proxy that says so" do
    assert page_base(%{"host" => "192.168.1.20:2022"}) == "http://192.168.1.20:2022"

    assert page_base(%{"host" => "beep.example.org", "x-forwarded-proto" => "https"}) ==
             "https://beep.example.org"

    assert page_base(%{
             "host" => "127.0.0.1:2022",
             "x-forwarded-host" => "beep.example.org, inner",
             "x-forwarded-proto" => "https, http"
           }) == "https://beep.example.org"

    # A scheme that isn't one is left out.
    assert page_base(%{"host" => "10.0.0.2", "x-forwarded-proto" => "javascript"}) ==
             "http://10.0.0.2"
  end
end
