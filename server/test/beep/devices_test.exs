defmodule Beep.DevicesTest do
  use Beep.DataCase, async: true

  import Beep.AccountsFixtures
  import Swoosh.TestAssertions, only: [assert_no_email_sent: 0]

  alias Beep.Devices

  describe "codes" do
    test "a code signs one phone in, once, typed with or without its dash" do
      user = user_fixture()
      {code, _expires} = Devices.start_code(user)
      assert code =~ ~r/^[2-9A-Z]{4}-[2-9A-Z]{4}$/

      typed = code |> String.replace("-", "") |> String.downcase()
      assert {:ok, %{device: device, key: key}} = Devices.sign_in_with_code(typed, "Pixel")
      assert device.user_id == user.id
      assert device.name == "Pixel"
      assert is_binary(key) and byte_size(key) >= 40

      assert {:error, :invalid} = Devices.sign_in_with_code(code, "Pixel")
    end

    test "a wrong or expired code is refused" do
      user = user_fixture()
      assert {:error, :invalid} = Devices.sign_in_with_code("ABCD-EFGH", "x")

      {code, _} = Devices.start_code(user)
      Repo.update_all(Devices.SignIn, set: [expires_at: DateTime.add(DateTime.utc_now(), -1)])
      assert {:error, :invalid} = Devices.sign_in_with_code(code, "x")
    end

    test "a code's QR code link is the server's /link/ with the code, and signs in" do
      user = user_fixture()
      {code, _} = Devices.start_code(user)
      url = Devices.link_url("http://192.168.1.20:2022", code)
      assert url == "http://192.168.1.20:2022/link/" <> String.replace(code, "-", "")

      [_, from_link] = String.split(url, "/link/")
      assert {:ok, _} = Devices.sign_in_with_code(from_link, "Pixel")
    end
  end

  describe "the app a phone signed in from" do
    test "is kept at sign-in and with each token, and an older phone keeps what it said" do
      user = user_fixture()
      {code, _} = Devices.start_code(user)

      app = %{"app" => "com.cbishopvelti.beep", "app_version" => "0.1.190"}
      assert {:ok, %{device: d, key: key}} = Devices.sign_in_with_code(code, "Pixel", app)
      assert {d.app, d.app_version} == {"com.cbishopvelti.beep", "0.1.190"}

      # Updated: the next token says so.
      assert {:ok, _} = Devices.token(d.id, key, %{app | "app_version" => "0.1.191"})
      assert Repo.get!(Devices.Device, d.id).app_version == "0.1.191"

      # Nothing said: nothing forgotten.
      assert {:ok, _} = Devices.token(d.id, key)
      assert Repo.get!(Devices.Device, d.id).app_version == "0.1.191"
    end

    test "a phone signed in before it says once it asks for a token" do
      user = user_fixture()
      {code, _} = Devices.start_code(user)
      assert {:ok, %{device: d, key: key}} = Devices.sign_in_with_code(code, "Pixel")
      assert d.app == nil and d.app_version == nil

      assert {:ok, _} = Devices.token(d.id, key, %{"app" => "com.cbishopvelti.beep"})
      assert %{app: "com.cbishopvelti.beep", app_version: nil} = Repo.get!(Devices.Device, d.id)
    end

    test "a package that isn't one is left out" do
      user = user_fixture()
      {code, _} = Devices.start_code(user)
      app = %{"app" => "<b>x</b>", "app_version" => String.duplicate("9", 80)}
      assert {:ok, %{device: d}} = Devices.sign_in_with_code(code, "Pixel", app)
      assert d.app == nil
      assert String.length(d.app_version) == 30
    end

    test "is named as its launcher icon names it" do
      assert Devices.app_name("com.cbishopvelti.beep") == "Beep Test"
      assert Devices.app_name("org.other") == "org.other"
      assert Devices.app_name(nil) == nil
    end
  end

  test "email and password sign a phone in" do
    user = user_fixture() |> set_password()

    assert {:ok, %{device: d}} =
             Devices.sign_in_with_password(user.email, valid_user_password(), "")

    assert d.user_id == user.id and d.name == "Phone"
    assert {:error, :invalid} = Devices.sign_in_with_password(user.email, "wrong", "x")
  end

  describe "tokens" do
    setup do
      user = user_fixture()
      {code, _} = Devices.start_code(user)
      {:ok, %{device: device, key: key}} = Devices.sign_in_with_code(code, "Pixel")
      %{user: user, device: device, key: key}
    end

    test "a device key gets a token that the bdb node accepts as the user", ctx do
      assert {:ok, %{token: token, user_id: uid}} = Devices.token(ctx.device.id, ctx.key)
      assert uid == ctx.user.id
      assert {:ok, handle} = Bdb.authenticate(Beep.DB, token)
      assert handle.role == "authenticated"
      assert Repo.get!(Devices.Device, ctx.device.id).last_seen_at
    end

    test "a wrong key gets nothing", ctx do
      assert {:error, :invalid} = Devices.token(ctx.device.id, "nope")
      assert {:error, :invalid} = Devices.token(Ecto.UUID.generate(), ctx.key)
    end

    test "unlinking stops the key and the tokens already given out", ctx do
      {:ok, %{token: token}} = Devices.token(ctx.device.id, ctx.key)
      assert :ok = Devices.unlink(ctx.user, ctx.device.id)
      assert {:error, :invalid} = Devices.token(ctx.device.id, ctx.key)
      assert {:error, %{code: "28000"}} = Bdb.authenticate(Beep.DB, token)
      assert Devices.list_devices(ctx.user) == []
    end

    test "an ended sign-in is kept, and only its key hears how and when", ctx do
      assert :ok = Devices.unlink(ctx.user, ctx.device.id)
      assert %{how: "unlinked", at: %DateTime{}} = Devices.signed_out(ctx.device.id, ctx.key)
      assert Devices.signed_out(ctx.device.id, "nope") == nil
      assert Devices.signed_out(Ecto.UUID.generate(), ctx.key) == nil

      assert [%{how: "unlinked", name: "Pixel", device_id: id}] = Devices.list_sign_outs(ctx.user)
      assert id == ctx.device.id
      assert Devices.list_sign_outs(user_fixture()) == []

      {code, _} = Devices.start_code(ctx.user)

      {:ok, %{device: d, key: key}} =
        Devices.sign_in_with_code(code, "Pixel", %{"app" => "com.cbishopvelti.blink.calls"})

      assert :ok = Devices.sign_out(d.id, key)
      assert %{how: "signed_out"} = Devices.signed_out(d.id, key)

      # Both in the same second here, so in either order.
      assert [%{how: "signed_out", app: "com.cbishopvelti.blink.calls"}, %{how: "unlinked"}] =
               ctx.user |> Devices.list_sign_outs() |> Enum.sort_by(& &1.how)

      Devices.list_sign_outs(ctx.user)
    end

    test "another user can't unlink it", ctx do
      assert {:error, :not_found} = Devices.unlink(user_fixture(), ctx.device.id)
    end
  end

  describe "synced tables" do
    # Writes as an end user run outside the test's sandbox transaction, so these use fresh ids.
    test "a user sees and writes only their own rows" do
      alice = Ecto.UUID.generate()
      bob = Ecto.UUID.generate()
      as_alice = Bdb.as_role(Beep.DB, "authenticated", %{"sub" => alice})
      as_bob = Bdb.as_role(Beep.DB, "authenticated", %{"sub" => bob})

      insert =
        "INSERT INTO results (id, owner_id, f, t, entry) VALUES ($1, $2, $3, 1765880000000, '{}')"

      f = "beeptest.1765880000.csv"
      assert {:ok, 1} = Bdb.execute(as_alice, insert, [uuid(), dump(alice), f])
      assert {:error, %{code: "42501"}} = Bdb.execute(as_alice, insert, [uuid(), dump(bob), f])

      mine = "SELECT f FROM results WHERE owner_id = $1"
      assert {:ok, %{rows: [[^f]]}} = Bdb.query(as_alice, mine, [dump(alice)])
      assert {:ok, %{rows: []}} = Bdb.query(as_bob, mine, [dump(alice)])
    end
  end

  defp uuid, do: Ecto.UUID.bingenerate()
  defp dump(id), do: Ecto.UUID.dump!(id)
end
