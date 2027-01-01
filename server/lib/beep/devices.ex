defmodule Beep.Devices do
  @moduledoc """
  Signing phones in, and the tokens they sync with (as blink's `Blink.Devices`).

  A phone signs in one of two ways, and each gives it a device: an id and a long random key that
  only the phone holds (the server keeps its hash).

    * a code the Phones page shows to a signed-in user, typed in on the phone
      (`start_code/1`, `sign_in_with_code/2`);
    * email and password (`sign_in_with_password/3`).

  With its key the phone gets a short-lived JWT (`token/2`) for the bdb node's sync hub on
  `/v1/ws`. The token's `sub` is the user's id, so the hub's row policies (`owner_id =
  bdb.uid()::uuid`) show and accept only the user's rows, and `did` names the device, so
  unlinking it (`unlink/2`) ends its open sync at once and refuses its tokens from then on.

  Each way in, and each token, can carry the app the phone signed in from (`app`, its Android
  package, and `app_version`).

  A user's open Phones pages hear of every change to their devices (`channel/1`): one signing
  in, being unlinked or signing out, and syncing.
  """

  import Ecto.Query

  alias Beep.Accounts
  alias Beep.Accounts.User
  alias Beep.Devices.{Device, SignIn, SignOut}
  alias Beep.Repo

  @sign_in_minutes 10
  @token_seconds 15 * 60
  @code_alphabet ~c"23456789ABCDEFGHJKLMNPQRSTUVWXYZ"
  @code_length 8

  # The apps a phone can sign in from, by package, and the names their launcher icons show.
  @apps %{"com.cbishopvelti.beep" => "Beep Test"}

  ## Devices

  @doc """
  The name of the app a phone signed in from, given its package: `"Beep Test"`, the package
  itself for any other, and nil when the phone didn't say.
  """
  def app_name(nil), do: nil
  def app_name(package), do: Map.get(@apps, package, package)

  @doc """
  Where a user's open pages hear that their devices changed: Hologram's realtime channel, which
  `BeepWeb.DevicesPage` subscribes to and gets `:devices_changed` on.
  """
  def channel(user_id), do: {:devices, user_id}

  @doc "The user's devices, newest first."
  def list_devices(%User{id: user_id}) do
    Repo.all(from d in Device, where: d.user_id == ^user_id, order_by: [desc: d.inserted_at])
  end

  @doc """
  Removes one of the user's devices: its key stops working, its tokens are refused and its open
  sync connection is closed. `how` says who ended it, `"unlinked"` (the Phones page) or
  `"signed_out"` (the phone itself, `sign_out/2`): it is kept (`Beep.Devices.SignOut`), so the
  phone hears why at its next token, and the Phones page lists it.
  """
  def unlink(%User{id: user_id}, device_id, how \\ "unlinked")
      when how in ["unlinked", "signed_out"] do
    case Repo.get_by(Device, id: device_id, user_id: user_id) do
      nil ->
        {:error, :not_found}

      device ->
        Repo.transact(fn ->
          Repo.insert!(%SignOut{
            user_id: user_id,
            device_id: device.id,
            key_hash: device.key_hash,
            name: device.name,
            app: device.app,
            app_version: device.app_version,
            how: how,
            signed_in_at: device.inserted_at
          })

          Repo.delete!(device)
          {:ok, device}
        end)

        Bdb.revoke_sessions(Beep.DB, user_id, %{"did" => device.id})
        changed(user_id)
        :ok
    end
  end

  @doc "Signs a device out with its own key (the phone's Sign out)."
  def sign_out(device_id, key) do
    case device_by_key(device_id, key) do
      nil -> {:error, :invalid}
      device -> unlink(%User{id: device.user_id}, device.id, "signed_out")
    end
  end

  @doc """
  How the sign-in of the device with this id and key ended, when it was unlinked or signed out:
  `%{how: "unlinked" | "signed_out", at: DateTime}`, or nil (a key that never worked, or a device
  that ended before these were kept). Only the phone holding the key hears it.
  """
  def signed_out(device_id, key) when is_binary(device_id) and is_binary(key) do
    with {:ok, id} <- Ecto.UUID.cast(device_id),
         {:ok, bytes} <- decode(key),
         %SignOut{} = s <-
           Repo.one(
             from s in SignOut,
               where: s.device_id == ^id,
               order_by: [desc: s.inserted_at],
               limit: 1
           ),
         true <- Plug.Crypto.secure_compare(s.key_hash, hash(bytes)) do
      %{how: s.how, at: s.inserted_at}
    else
      _ -> nil
    end
  end

  def signed_out(_, _), do: nil

  @doc "The user's latest ended sign-ins (`Beep.Devices.SignOut`), newest first."
  def list_sign_outs(%User{id: user_id}, limit \\ 10) do
    Repo.all(
      from s in SignOut,
        where: s.user_id == ^user_id,
        order_by: [desc: s.inserted_at],
        limit: ^limit
    )
  end

  ## Codes (and QR codes)

  @doc """
  A code for the user's next phone, valid for ten minutes. Returns the code, shown as
  `XXXX-XXXX`, and when it expires.
  """
  def start_code(%User{id: user_id}) do
    code = random_code()

    sign_in =
      Repo.insert!(%SignIn{
        kind: "code",
        user_id: user_id,
        code_hash: hash(normalize_code(code)),
        expires_at: expiry()
      })

    {format_code(code), sign_in.expires_at}
  end

  @doc """
  What a code's QR code holds: `<base_url>/link/<code>`. The Beep Test app's scanner reads the
  server and code from it; the phone's own camera opens it in the browser, a page that opens the
  app with them (`BeepWeb.DeviceLinkController`).
  """
  def link_url(base_url, code), do: "#{base_url}/link/#{normalize_code(code)}"

  @doc """
  Signs a phone in with a code from `start_code/1`, typed with or without its dash. `app` is
  what the phone says of its app (`%{"app" => package, "app_version" => version}`, as the API's
  params have them), here and in the other ways in.
  """
  def sign_in_with_code(code, device_name, app \\ %{}) when is_binary(code) do
    now = now()

    Repo.transact(fn ->
      with %SignIn{} = s <-
             Repo.get_by(SignIn, kind: "code", code_hash: hash(normalize_code(code))),
           true <- usable?(s, now) || {:error, :invalid} do
        Repo.update!(Ecto.Changeset.change(s, used_at: now))
        create_device(s.user_id, device_name, app)
      else
        nil -> {:error, :invalid}
        error -> error
      end
    end)
    |> created()
  end

  ## Email and password

  def sign_in_with_password(email, password, device_name, app \\ %{})
      when is_binary(email) and is_binary(password) do
    case Accounts.get_user_by_email_and_password(email, password) do
      %User{id: user_id} ->
        Repo.transact(fn -> create_device(user_id, device_name, app) end) |> created()

      nil ->
        {:error, :invalid}
    end
  end

  @doc """
  The device whose id and key these are (a phone asking something of the server), or nil when the key is wrong or the device was unlinked.
  """
  def authenticate(device_id, key), do: device_by_key(device_id, key)

  ## Tokens

  @doc """
  A sync token for a device: `{:ok, %{token:, expires_at:, user_id:}}`, or `{:error, :invalid}`
  when the key is wrong or the device was unlinked. `app` is what the phone says of its app now
  (`sign_in_with_code/3`), kept when it changed; a phone that says nothing keeps what it said
  before. It can also carry the maximum heart rate in the phone's Settings (`"max_heart_rate"`,
  `Beep.Accounts.keep_max_heart_rate/2`), which the user's open Heart rate pages then follow.
  """
  def token(device_id, key, app \\ %{}) do
    case device_by_key(device_id, key) do
      nil ->
        {:error, :invalid}

      device ->
        now = System.system_time(:second)
        exp = now + @token_seconds

        claims = %{
          "sub" => device.user_id,
          "role" => "authenticated",
          "did" => device.id,
          "iat" => now,
          "exp" => exp
        }

        touch(device, app)

        if is_map(app) and Accounts.keep_max_heart_rate(device.user_id, app["max_heart_rate"]),
          do: Beep.Results.changed(device.user_id)

        {:ok, %{token: sign(claims), expires_at: exp, user_id: device.user_id}}
    end
  end

  defp touch(device, app) do
    device
    |> Ecto.Changeset.change([last_seen_at: now()] ++ app_fields(app, device))
    |> Repo.update!()

    changed(device.user_id)
  end

  @doc """
  The bdb node's `:jwt` option: verifies tokens from `token/2` and refuses those of unlinked
  devices. It reads the secret when the node starts.
  """
  def jwt_verifier do
    Bdb.Auth.verifier(secret: secret(), revoked: &revoked?/1)
  end

  # Checked on every connection's authentication (a small strong read).
  defp revoked?(%{claims: %{"did" => did}}) when is_binary(did) do
    not Repo.exists?(from d in Device, where: d.id == ^did)
  rescue
    _ -> true
  end

  defp revoked?(_verified), do: true

  ## Helpers

  defp create_device(user_id, name, app) do
    key = :crypto.strong_rand_bytes(32)

    device =
      Repo.insert!(
        struct!(
          %Device{user_id: user_id, name: device_name(name), key_hash: hash(key)},
          app_fields(app, %Device{})
        )
      )

    {:ok, %{device: device, key: encode(key)}}
  end

  # Tells the user's open Phones pages, once the device is written.
  defp created({:ok, %{device: device}} = result) do
    changed(device.user_id)
    result
  end

  defp created(other), do: other

  defp changed(user_id) do
    if Hologram.enabled?(),
      do: Hologram.Realtime.broadcast_action(channel(user_id), :devices_changed, %{})

    :ok
  end

  # What the phone said of its app, as the device's fields, leaving out what it didn't say or what
  # is already there. A package is letters, digits, dots and underscores; a version is short.
  defp app_fields(app, device) when is_map(app) do
    app_field =
      case app["app"] do
        p when is_binary(p) -> if p =~ ~r/^[A-Za-z0-9_.]{1,100}$/, do: p
        _ -> nil
      end

    version =
      case app["app_version"] do
        v when is_binary(v) and v != "" -> v |> String.trim() |> String.slice(0, 30)
        _ -> nil
      end

    [app: app_field, app_version: version]
    |> Enum.reject(fn {k, v} -> v == nil or v == Map.get(device, k) end)
  end

  defp app_fields(_, _), do: []

  defp device_by_key(device_id, key) when is_binary(device_id) and is_binary(key) do
    with {:ok, id} <- Ecto.UUID.cast(device_id),
         {:ok, bytes} <- decode(key),
         %Device{} = d <- Repo.get(Device, id),
         true <- Plug.Crypto.secure_compare(d.key_hash, hash(bytes)) do
      d
    else
      _ -> nil
    end
  end

  defp device_by_key(_, _), do: nil

  defp device_name(name) when is_binary(name) do
    case String.trim(name) do
      "" -> "Phone"
      n -> String.slice(n, 0, 60)
    end
  end

  defp device_name(_), do: "Phone"

  defp usable?(%SignIn{used_at: nil, expires_at: exp}, now), do: DateTime.compare(exp, now) == :gt
  defp usable?(_, _), do: false

  defp random_code do
    for <<i::5 <- :crypto.strong_rand_bytes(5)>>, into: "", do: <<Enum.at(@code_alphabet, i)>>
  end

  defp normalize_code(code), do: code |> String.upcase() |> String.replace(~r/[^0-9A-Z]/, "")

  defp format_code(code) do
    {a, b} = String.split_at(code, div(@code_length, 2))
    a <> "-" <> b
  end

  defp hash(bytes), do: :crypto.hash(:sha256, bytes)
  defp encode(bytes), do: Base.url_encode64(bytes, padding: false)
  defp decode(text) when is_binary(text), do: Base.url_decode64(text, padding: false)

  defp now, do: DateTime.utc_now(:second)
  defp expiry, do: DateTime.add(now(), @sign_in_minutes * 60)

  # HS256, with a key derived from the endpoint's secret_key_base.
  defp sign(claims) do
    header = encode(Jason.encode!(%{"alg" => "HS256", "typ" => "JWT"}))
    body = encode(Jason.encode!(claims))
    input = header <> "." <> body
    input <> "." <> encode(:crypto.mac(:hmac, :sha256, secret(), input))
  end

  defp secret do
    base = Application.fetch_env!(:beep, BeepWeb.Endpoint)[:secret_key_base]
    Plug.Crypto.KeyGenerator.generate(base, "beep device tokens", length: 32)
  end
end
