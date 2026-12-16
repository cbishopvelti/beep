defmodule BeepWeb.SyncSocket do
  @moduledoc """
  Serves bdb's sync API (`/v1/ws`, which phones sync over) on the web app's own port.

  bdb's WebSocket listener owns its sockets, so it can't be mounted in Phoenix. Instead it
  listens on loopback, on a port the OS picks, and this plug relays to it: it opens the
  connection to bdb and does bdb's handshake with the phone's own subprotocols (the frame
  encoding, and the token when the phone sends it there), answers the phone with what bdb chose,
  and then passes frames both ways (`BeepWeb.SyncSocket.Relay`). bdb authenticates and closes
  connections itself, so the relay only carries frames: a revoked token's close reaches the
  phone as bdb sent it.
  """

  @behaviour Plug

  import Plug.Conn

  alias BeepWeb.SyncSocket.Relay

  @impl Plug
  def init(opts), do: opts

  @impl Plug
  def call(%Plug.Conn{path_info: ["v1", "ws"]} = conn, _opts) do
    case WebSockAdapter.UpgradeValidation.validate_upgrade(conn) do
      :ok -> relay(conn)
      # Not a WebSocket upgrade: answered here, without contacting bdb.
      {:error, reason} -> conn |> put_resp_header("upgrade", "websocket") |> refuse(426, reason)
    end
  end

  def call(conn, _opts), do: conn

  defp relay(conn) do
    offered =
      conn
      |> get_req_header("sec-websocket-protocol")
      |> Enum.flat_map(&String.split(&1, ","))
      |> Enum.map(&String.trim/1)
      |> Enum.reject(&(&1 == ""))

    case Relay.connect(Bdb.port(Beep.DB, :ws), offered) do
      {:ok, backend} ->
        conn
        |> then(fn c ->
          if backend.protocol,
            do: put_resp_header(c, "sec-websocket-protocol", backend.protocol),
            else: c
        end)
        |> WebSockAdapter.upgrade(Relay, backend,
          timeout: :infinity,
          compress: false,
          # bdb's own limit, above WebSockAdapter's 10MB default.
          max_frame_size: 16 * 1024 * 1024
        )
        |> halt()

      {:error, status, body} ->
        refuse(conn, status, body)
    end
  end

  defp refuse(conn, status, body),
    do: conn |> put_resp_content_type("text/plain") |> send_resp(status, body) |> halt()
end

defmodule BeepWeb.SyncSocket.Relay do
  @moduledoc """
  One phone's sync connection: a WebSock handler on the phone's side, and a WebSocket client of
  bdb's listener on the other (framing from `Bdb.Ws.Rfc6455`). Runs in the phone's connection
  process, which also owns the socket to bdb.
  """

  @behaviour WebSock

  alias Bdb.Ws.Rfc6455

  @handshake_timeout 5_000
  @max_payload 64 * 1024 * 1024

  @doc """
  Opens a connection to bdb's listener on `port` and does its handshake, offering `protocols`.
  Returns the state for the relay (`protocol` is what bdb selected), or the status and body to
  answer the phone with.
  """
  def connect(port, protocols, path \\ "/v1/ws")
  def connect(nil, _protocols, _path), do: {:error, 503, "sync is off"}

  def connect(port, protocols, path) do
    key = Base.encode64(:crypto.strong_rand_bytes(16))

    request = [
      "GET #{path} HTTP/1.1\r\n",
      "Host: 127.0.0.1:#{port}\r\n",
      "Upgrade: websocket\r\n",
      "Connection: Upgrade\r\n",
      "Sec-WebSocket-Key: #{key}\r\n",
      "Sec-WebSocket-Version: 13\r\n",
      if(protocols != [],
        do: "Sec-WebSocket-Protocol: #{Enum.join(protocols, ", ")}\r\n",
        else: []
      ),
      "\r\n"
    ]

    with {:ok, socket} <-
           :gen_tcp.connect(
             {127, 0, 0, 1},
             port,
             [:binary, active: false, nodelay: true, send_timeout: 30_000],
             2_000
           ),
         :ok <- send_or_close(socket, request),
         {:ok, head, rest} <- read_head(socket, ""),
         {:ok, protocol} <- check_response(head, key, socket) do
      {:ok, %{socket: socket, buf: rest, protocol: protocol, fragments: nil}}
    else
      {:error, status, body} -> {:error, status, body}
      {:error, _reason} -> {:error, 503, "sync is unavailable"}
    end
  end

  defp send_or_close(socket, data) do
    with {:error, _} = e <- :gen_tcp.send(socket, data) do
      :gen_tcp.close(socket)
      e
    end
  end

  defp read_head(socket, acc) do
    case :binary.split(acc, "\r\n\r\n") do
      [head, rest] ->
        {:ok, head, rest}

      [_] when byte_size(acc) > 16_384 ->
        :gen_tcp.close(socket)
        {:error, :too_large}

      [_] ->
        case :gen_tcp.recv(socket, 0, @handshake_timeout) do
          {:ok, data} ->
            read_head(socket, acc <> data)

          {:error, _} = e ->
            :gen_tcp.close(socket)
            e
        end
    end
  end

  defp check_response(head, key, socket) do
    [status_line | lines] = String.split(head, "\r\n")

    headers =
      for line <- lines, [k, v] <- [String.split(line, ":", parts: 2)] do
        {String.downcase(String.trim(k)), String.trim(v)}
      end

    accept = Rfc6455.accept_key(key)

    case String.split(status_line, " ", parts: 3) do
      ["HTTP/1.1", "101" | _] ->
        if List.keyfind(headers, "sec-websocket-accept", 0) == {"sec-websocket-accept", accept} do
          {:ok, proplist_get(headers, "sec-websocket-protocol")}
        else
          :gen_tcp.close(socket)
          {:error, 502, "bad handshake from sync"}
        end

      [_, status | _] ->
        :gen_tcp.close(socket)

        case Integer.parse(status) do
          {code, _} when code in 400..599 -> {:error, code, "sync refused the connection"}
          _ -> {:error, 502, "bad handshake from sync"}
        end
    end
  end

  defp proplist_get(headers, key) do
    case List.keyfind(headers, key, 0) do
      {_, v} -> v
      nil -> nil
    end
  end

  ## The phone's side

  @impl WebSock
  def init(state) do
    :ok = :inet.setopts(state.socket, active: :once)
    # Bytes bdb sent right after its handshake.
    relay_from_bdb(state, "")
  end

  @impl WebSock
  def handle_in({payload, opcode: opcode}, state) when opcode in [:binary, :text] do
    op = if opcode == :binary, do: Rfc6455.op_binary(), else: Rfc6455.op_text()

    case to_bdb(state, op, payload) do
      :ok -> {:ok, state}
      {:error, _} -> {:stop, :normal, {1011, "sync is unavailable"}, state}
    end
  end

  @impl WebSock
  def handle_info({:tcp, socket, data}, %{socket: socket} = state) do
    :ok = :inet.setopts(socket, active: :once)
    relay_from_bdb(state, data)
  end

  def handle_info({:tcp_closed, socket}, %{socket: socket} = state),
    do: {:stop, :normal, {1011, "sync closed the connection"}, state}

  def handle_info({:tcp_error, socket, _reason}, %{socket: socket} = state),
    do: {:stop, :normal, {1011, "sync connection failed"}, state}

  def handle_info(_msg, state), do: {:ok, state}

  @impl WebSock
  def terminate(reason, state) do
    # The phone closed (or went away): tell bdb with a code a close frame may carry.
    code =
      case reason do
        :timeout -> 1001
        {:error, _} -> 1011
        _ -> 1000
      end

    _ = :gen_tcp.send(state.socket, Rfc6455.close_frame(code, "", mask()))
    :gen_tcp.close(state.socket)
    :ok
  end

  ## bdb's side

  defp to_bdb(state, opcode, payload),
    do: :gen_tcp.send(state.socket, Rfc6455.encode(opcode, payload, true, mask()))

  defp mask, do: :crypto.strong_rand_bytes(4)

  # Parses what bdb sent and pushes whole messages to the phone.
  defp relay_from_bdb(state, data) do
    collect(%{state | buf: state.buf <> data}, [])
  end

  defp collect(state, out) do
    case Rfc6455.parse(state.buf, masked: false, max_payload: @max_payload) do
      :more ->
        push(Enum.reverse(out), state)

      {:error, code, reason} ->
        {:stop, :normal, {code, reason}, state}

      {:ok, {fin, opcode, payload}, rest} ->
        state = %{state | buf: rest}
        frame(state, out, fin, opcode, payload)
    end
  end

  @continuation 0x0
  @text 0x1
  @binary 0x2
  @close 0x8
  @ping 0x9

  defp frame(state, out, fin, op, payload) when op in [@text, @binary] do
    kind = if op == @text, do: :text, else: :binary

    if fin,
      do: collect(state, [{kind, payload} | out]),
      else: collect(%{state | fragments: {kind, [payload]}}, out)
  end

  defp frame(%{fragments: {kind, parts}} = state, out, fin, @continuation, payload) do
    parts = [payload | parts]

    if fin do
      message = parts |> Enum.reverse() |> IO.iodata_to_binary()
      collect(%{state | fragments: nil}, [{kind, message} | out])
    else
      collect(%{state | fragments: {kind, parts}}, out)
    end
  end

  defp frame(state, out, _fin, @close, payload) do
    {code, reason} =
      case payload do
        <<code::16, reason::binary>> -> {code, reason}
        _ -> {1000, ""}
      end

    # Deliver what came before the close, then close the phone's side the same way.
    {:stop, :normal, {code, reason}, Enum.reverse(out), state}
  end

  defp frame(state, out, _fin, @ping, payload) do
    _ = :gen_tcp.send(state.socket, Rfc6455.encode(0xA, payload, true, mask()))
    collect(state, out)
  end

  defp frame(state, out, _fin, _op, _payload), do: collect(state, out)

  defp push([], state), do: {:ok, state}
  defp push(messages, state), do: {:push, messages, state}
end
