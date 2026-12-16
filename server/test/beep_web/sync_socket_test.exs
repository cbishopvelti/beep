defmodule BeepWeb.SyncSocketTest do
  # Not async: the bdb node checks tokens from its own processes, which see the test's data only
  # in shared sandbox mode.
  use Beep.DataCase, async: false

  import Beep.AccountsFixtures

  alias Bdb.Ws.{Frame, Rfc6455}
  alias Beep.Devices

  # The relay behind a real HTTP server, as the endpoint serves it.
  setup do
    {:ok, server} =
      start_supervised({Bandit, plug: BeepWeb.SyncSocket, port: 0, ip: :loopback})

    {:ok, {_ip, port}} = ThousandIsland.listener_info(server)
    %{port: port}
  end

  test "frames go through to bdb and back", %{port: port} do
    {:ok, ws, protocol} = open(port, ["bdb.v1.msgpack"])
    assert protocol == "bdb.v1.msgpack"

    send_frame(ws, 7, %Frame.Heartbeat{})
    assert %Frame{id: 7, msg: %Frame.Heartbeat{}} = recv_frame(ws)

    # A message larger than one TCP read, both ways.
    big = String.duplicate("x", 300_000)
    send_frame(ws, 8, %Frame.Query{sql: "SELECT length($1::text)", params: [big]})
    assert %Frame{id: 8} = recv_frame(ws)
  end

  test "a phone's token in the handshake, and unlinking closes the connection", %{port: port} do
    user = user_fixture()
    {code, _} = Devices.start_code(user)
    {:ok, %{device: device, key: key}} = Devices.sign_in_with_code(code, "Pixel")
    {:ok, %{token: token}} = Devices.token(device.id, key)

    {:ok, ws, "bdb.v1.msgpack"} = open(port, ["bdb.v1.msgpack", "bdb.jwt." <> token])
    send_frame(ws, 1, %Frame.Heartbeat{})
    assert %Frame{id: 1} = recv_frame(ws)

    :ok = Devices.unlink(user, device.id)
    assert {:close, 1008} = recv_until_close(ws)
  end

  test "bdb's refusal of a handshake reaches the client", %{port: port} do
    # A token with no frame encoding: bdb answers 400.
    assert {:error, 400} = open(port, ["bdb.jwt.abc"])
  end

  test "a plain GET is refused without contacting bdb", %{port: port} do
    {:ok, sock} = :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false])
    :ok = :gen_tcp.send(sock, "GET /v1/ws HTTP/1.1\r\nHost: localhost\r\n\r\n")
    {head, _} = read_head(sock, "")
    assert head =~ ~r"^HTTP/1.1 426"
  end

  test "other paths pass through" do
    conn = BeepWeb.SyncSocket.call(Plug.Test.conn(:get, "/v1/other"), [])
    refute conn.halted
  end

  ## A minimal WebSocket client.

  defp open(port, protocols) do
    {:ok, sock} = :gen_tcp.connect(~c"127.0.0.1", port, [:binary, active: false])
    key = Base.encode64(:crypto.strong_rand_bytes(16))

    :ok =
      :gen_tcp.send(sock, [
        "GET /v1/ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n",
        "Connection: Upgrade\r\nSec-WebSocket-Version: 13\r\n",
        "Sec-WebSocket-Key: #{key}\r\n",
        "Sec-WebSocket-Protocol: #{Enum.join(protocols, ", ")}\r\n\r\n"
      ])

    {head, rest} = read_head(sock, "")
    [status | headers] = String.split(head, "\r\n")

    case String.split(status, " ") do
      ["HTTP/1.1", "101" | _] ->
        proto =
          Enum.find_value(headers, fn h ->
            case String.split(h, ":", parts: 2) do
              [k, v] -> if String.downcase(k) == "sec-websocket-protocol", do: String.trim(v)
              _ -> nil
            end
          end)

        {:ok, %{sock: sock, buf: rest}, proto}

      [_, code | _] ->
        {:error, String.to_integer(code)}
    end
  end

  defp read_head(sock, acc) do
    case :binary.split(acc, "\r\n\r\n") do
      [head, rest] ->
        {head, rest}

      [_] ->
        {:ok, data} = :gen_tcp.recv(sock, 0, 5_000)
        read_head(sock, acc <> data)
    end
  end

  defp send_frame(ws, id, msg) do
    bin = Frame.encode(Frame.new(id, msg))
    mask = :crypto.strong_rand_bytes(4)
    :ok = :gen_tcp.send(ws.sock, Rfc6455.encode(Rfc6455.op_binary(), bin, true, mask))
  end

  # The next frame that isn't the server's heartbeat (id 0).
  defp recv_frame(ws) do
    case recv_ws(ws) do
      {{:binary, bin}, ws} ->
        case Frame.decode(bin) do
          {:ok, %Frame{id: 0, msg: %Frame.Heartbeat{}}} -> recv_frame(ws)
          {:ok, frame} -> frame
        end

      {other, _ws} ->
        flunk("expected a frame, got #{inspect(other)}")
    end
  end

  defp recv_until_close(ws) do
    case recv_ws(ws) do
      {{:close, code}, _} -> {:close, code}
      {:closed, _} -> :closed
      {_, ws} -> recv_until_close(ws)
    end
  end

  defp recv_ws(ws) do
    case Rfc6455.parse(ws.buf, masked: false, max_payload: 64 * 1024 * 1024) do
      {:ok, {true, 0x2, payload}, rest} ->
        {{:binary, payload}, %{ws | buf: rest}}

      {:ok, {true, 0x8, <<code::16, _::binary>>}, rest} ->
        {{:close, code}, %{ws | buf: rest}}

      {:ok, {_fin, _op, _payload}, rest} ->
        recv_ws(%{ws | buf: rest})

      :more ->
        case :gen_tcp.recv(ws.sock, 0, 5_000) do
          {:ok, data} -> recv_ws(%{ws | buf: ws.buf <> data})
          {:error, _} -> {:closed, ws}
        end
    end
  end
end
