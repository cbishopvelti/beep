defmodule Beep.Net do
  @moduledoc "This machine on the local network."

  @doc """
  This machine's IPv4 address on the local network: a private one (e.g. 192.168.1.20) if it
  has one, else any other that isn't loopback or link-local.
  """
  def lan_ip do
    with {:ok, ifs} <- :inet.getifaddrs() do
      ips =
        ifs
        |> Enum.filter(fn {_name, opts} -> :up in Keyword.get(opts, :flags, []) end)
        |> Enum.flat_map(fn {_name, opts} -> Keyword.get_values(opts, :addr) end)
        |> Enum.filter(&(tuple_size(&1) == 4 and not match?({127, _, _, _}, &1)))
        |> Enum.reject(&match?({169, 254, _, _}, &1))

      case Enum.find(ips, &private?/1) || List.first(ips) do
        nil -> nil
        ip -> ip |> :inet.ntoa() |> to_string()
      end
    else
      _ -> nil
    end
  end

  defp private?({10, _, _, _}), do: true
  defp private?({172, b, _, _}), do: b in 16..31
  defp private?({192, 168, _, _}), do: true
  defp private?(_), do: false
end
