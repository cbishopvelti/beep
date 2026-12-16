defmodule Beep.Apps.AdbTest do
  # Not async: it changes the app's config.
  use Beep.DataCase, async: false

  alias Beep.Apps.Adb

  # A stand-in for adb: `connect` hangs, the rest answer like adb does.
  @fake_adb """
  #!/bin/sh
  case "$1" in
    connect) sleep 30 ;;
    pair) echo "Successfully paired to $2 [guid=adb-test]" ;;
    disconnect) echo "disconnected $2" ;;
    devices) printf 'List of devices attached\\n' ;;
  esac
  """

  setup do
    dir = Path.join(System.tmp_dir!(), "beep-adb-#{System.unique_integer([:positive])}")
    File.mkdir_p!(dir)
    adb = Path.join(dir, "adb")
    File.write!(adb, @fake_adb)
    File.chmod!(adb, 0o755)
    old = Application.get_env(:beep, Beep.Apps)

    Application.put_env(:beep, Beep.Apps,
      adb_path: adb,
      adb_timeouts: %{connect: 500},
      adb_reach_timeout: 200
    )

    on_exit(fn ->
      if old,
        do: Application.put_env(:beep, Beep.Apps, old),
        else: Application.delete_env(:beep, Beep.Apps)

      File.rm_rf!(dir)
    end)

    {:ok, dir: dir}
  end

  test "the Apps page runs adb only for the first account, from this machine and its network" do
    first = Beep.AccountsFixtures.user_fixture()
    other = Beep.AccountsFixtures.user_fixture()
    # Made in the same second: the first account is the one made earlier.
    Beep.Repo.update_all(
      Ecto.Query.from(u in Beep.Accounts.User, where: u.id == ^first.id),
      set: [inserted_at: DateTime.add(DateTime.utc_now(:second), -3600)]
    )

    server = fn ip, headers, user ->
      %Hologram.Server{ip: ip, request_headers: headers, stash: %{current_user: user}}
    end

    local = server.("127.0.0.1", %{}, first)
    lan = server.("192.168.1.20", %{}, first)
    # A proxy connects from localhost, saying who it's for.
    proxied = server.("127.0.0.1", %{"x-forwarded-for" => "203.0.113.9"}, first)
    outside = server.("203.0.113.9", %{}, first)
    not_first = server.("127.0.0.1", %{}, other)

    assert BeepWeb.AppsPage.allowed?(local) and BeepWeb.AppsPage.allowed?(lan)

    refute BeepWeb.AppsPage.allowed?(proxied) or BeepWeb.AppsPage.allowed?(outside) or
             BeepWeb.AppsPage.allowed?(not_first)

    # Its commands do nothing for them: no adb, no answer.
    for op <- [:adb, :adb_qr_new, :adb_qr_wait, :build, :delete],
        server <- [proxied, not_first] do
      params = %{op: "connect", address: "10.0.0.2:5555", name: "x", password: "y", id: "1-abcd"}
      assert BeepWeb.AppsPage.command(op, params, server) == server
    end

    assert %{next_action: %{name: :done}} =
             BeepWeb.AppsPage.command(:adb, %{op: "devices"}, local)
  end

  test "a pairing that worked is remembered for next time", %{dir: dir} do
    path = Path.join([dir, "tmp", "adb-addresses.json"])
    put_config(adb_addresses_path: path)
    {:ok, l} = :gen_tcp.listen(0, ip: {127, 0, 0, 1})
    {:ok, port} = :inet.port(l)

    assert Adb.last_addresses() == %{pair: nil, connect: nil}

    # A wrong code never reaches adb, so there's nothing to remember.
    assert {:error, _} = Adb.pair("127.0.0.1:#{port}", "12")
    assert Adb.last_addresses() == %{pair: nil, connect: nil}

    assert {:ok, _} = Adb.pair("127.0.0.1:#{port}", "123456")
    assert Adb.last_addresses() == %{pair: "127.0.0.1:#{port}", connect: nil}
    :gen_tcp.close(l)
  end

  test "nothing is remembered without a file for it" do
    {:ok, l} = :gen_tcp.listen(0, ip: {127, 0, 0, 1})
    {:ok, port} = :inet.port(l)

    assert {:ok, _} = Adb.pair("127.0.0.1:#{port}", "123456")
    assert Adb.last_addresses() == %{pair: nil, connect: nil}
    :gen_tcp.close(l)
  end

  test "a saved address that isn't one is ignored", %{dir: dir} do
    path = Path.join(dir, "adb-addresses.json")
    File.write!(path, ~s({"pair": "-x:1", "connect": "192.168.1.20:41234"}))
    put_config(adb_addresses_path: path)

    assert Adb.last_addresses() == %{pair: nil, connect: "192.168.1.20:41234"}
  end

  test "host is the address without its port" do
    assert Adb.host("192.168.1.20:37123") == "192.168.1.20"
    assert Adb.host("[fe80::1]:37123") == "[fe80::1]"
    assert Adb.host("192.168.1.20") == nil
    assert Adb.host(nil) == nil
  end

  defp put_config(extra) do
    Application.put_env(
      :beep,
      Beep.Apps,
      Keyword.merge(Application.get_env(:beep, Beep.Apps), extra)
    )
  end

  test "a mistyped address gives up at once, without running adb" do
    # A port nothing listens on.
    {:ok, l} = :gen_tcp.listen(0, ip: {127, 0, 0, 1})
    {:ok, port} = :inet.port(l)
    :gen_tcp.close(l)

    assert {:error, message} = Adb.connect("127.0.0.1:#{port}")
    assert message =~ "Nothing answered at 127.0.0.1:#{port}"

    assert {:error, message} = Adb.pair("127.0.0.1:#{port}", "123456")
    assert message =~ "Nothing answered"
  end

  test "adb that hangs is stopped after its timeout" do
    {:ok, l} = :gen_tcp.listen(0, ip: {127, 0, 0, 1})
    {:ok, port} = :inet.port(l)

    {time, result} = :timer.tc(fn -> Adb.connect("127.0.0.1:#{port}") end)
    assert {:error, message} = result
    assert message =~ "didn't answer"
    assert time < 3_000_000
    :gen_tcp.close(l)
  end

  test "a malformed address is refused" do
    assert {:error, message} = Adb.connect("192.168.1.20")
    assert message =~ "IP address and port"
  end

  describe "pairing by QR code" do
    test "the QR code holds a new name and password, in the form the phone reads" do
      a = Adb.qr_pairing()
      b = Adb.qr_pairing()

      assert a.name =~ ~r/^beep-[a-z0-9]{8}$/
      assert a.password =~ ~r/^[a-z0-9]{12}$/
      assert a.text == "WIFI:T:ADB;S:#{a.name};P:#{a.password};;"
      assert a.name != b.name and a.password != b.password
    end

    test "finds the phone's pairing address by the QR code's name" do
      output = """
      List of discovered mdns services
      adb-8TPVW8ROMNBUMF85-VeqzpR	_adb-tls-connect._tcp	192.168.2.128:39759
      beep-other222	_adb-tls-pairing._tcp	192.168.2.50:40001
      beep-abcd2345	_adb-tls-pairing._tcp.	192.168.2.128:37123
      """

      assert Adb.pairing_address(output, "beep-abcd2345") == "192.168.2.128:37123"
      assert Adb.pairing_address(output, "beep-zzzz2345") == nil
      # Only pairing services: a phone's connect service under the name isn't one.
      assert Adb.pairing_address(output, "adb-8TPVW8ROMNBUMF85-VeqzpR") == nil
    end

    test "pairs once the phone shows up, with the QR code's password", %{dir: dir} do
      log = Path.join(dir, "calls.log")
      seen = Path.join(dir, "seen")

      # The phone shows up on the second look.
      fake_adb(dir, """
      echo "$@" >> #{log}
      case "$1" in
        mdns)
          echo "List of discovered mdns services"
          if [ -e #{seen} ]; then printf 'beep-abcd2345\t_adb-tls-pairing._tcp\t192.168.2.128:37123\n'; fi
          touch #{seen} ;;
        pair) echo "Successfully paired to $2 [guid=adb-8TPVW8ROMNBUMF85-VeqzpR]" ;;
        devices) printf 'List of devices attached\n' ;;
      esac
      """)

      put_config(adb_addresses_path: Path.join(dir, "adb-addresses.json"))

      assert {:ok, message} = Adb.pair_qr("beep-abcd2345", "abcd2345efgh", 5_000)
      assert message =~ "Paired with the phone at 192.168.2.128"
      assert File.read!(log) =~ "pair 192.168.2.128:37123 abcd2345efgh\n"
      # Its address is filled in next time, as after pairing with a code.
      assert Adb.last_addresses().pair == "192.168.2.128:37123"
    end

    test "says to ask again when no phone has scanned it yet", %{dir: dir} do
      fake_adb(dir, ~s(echo "List of discovered mdns services"))
      assert Adb.pair_qr("beep-abcd2345", "abcd2345efgh", 500) == :waiting
    end

    test "says why when adb can't look on the network", %{dir: dir} do
      fake_adb(dir, ~s(echo "ERROR: mdns discovery is not available"; exit 1))

      assert {:error, "ERROR: mdns discovery" <> _} =
               Adb.pair_qr("beep-abcd2345", "abcd2345efgh")
    end

    test "says before showing a QR code whether adb can look for the phone", %{dir: dir} do
      fake_adb(dir, ~s(echo "List of discovered mdns services"))
      assert Adb.can_pair_by_qr() == :ok

      fake_adb(dir, ~s(echo "ERROR: mdns discovery is not available"; exit 1))
      assert {:error, "ERROR: mdns discovery" <> _} = Adb.can_pair_by_qr()

      put_config(adb_path: Path.join(dir, "no-adb-here"))
      assert {:error, _} = Adb.can_pair_by_qr()
    end

    test "refuses a name or password the page didn't make" do
      assert {:error, _} = Adb.pair_qr("-x", "abcd2345efgh")
      assert {:error, _} = Adb.pair_qr("beep-abcd2345", "--help")
    end
  end

  defp fake_adb(dir, script) do
    path = Path.join(dir, "adb-#{System.unique_integer([:positive])}")
    File.write!(path, "#!/bin/sh\n" <> script <> "\n")
    File.chmod!(path, 0o755)
    put_config(adb_path: path)
  end

  test "devices still work" do
    assert {:ok, []} = Adb.devices()
  end

  test "a phone's line says which version here it has, and offers the newest" do
    newest = %{
      id: "200-bbbbbbb",
      code: 200,
      ref: "main",
      commit: "bbbbbbb",
      subject: "B",
      source: "build"
    }

    older = %{
      id: "100-aaaaaaa",
      code: 100,
      ref: "main",
      commit: "aaaaaaa",
      subject: "A",
      source: "build"
    }

    versions = [newest, older]

    line = BeepWeb.AppsPage.phone_line({:ok, %{code: 200, name: "0.1.0"}}, versions)
    assert line.update == "Up to date"
    assert line.button == "Reinstall"
    assert line.installed =~ "main @ bbbbbbb: B"

    line = BeepWeb.AppsPage.phone_line({:ok, %{code: 100, name: "0.1.0"}}, versions)
    assert line.update == "A newer build is here"
    assert line.newest == "200-bbbbbbb"

    # A newer build than any here: no button that would go back.
    line = BeepWeb.AppsPage.phone_line({:ok, %{code: 300, name: "0.1.0"}}, versions)
    assert line.newest == nil
    assert line.installed =~ "Has a build of"

    line = BeepWeb.AppsPage.phone_line({:ok, nil}, versions)
    assert line.installed == "Beep Test isn't installed"
    assert line.button == "Install the newest"

    assert BeepWeb.AppsPage.phone_line({:ok, nil}, []).newest == nil
  end

  test "an install that would go back says why, and isn't forced", %{dir: dir} do
    log = Path.join(dir, "calls.log")

    fake_adb(dir, """
    echo "$@" >> #{log}
    case "$1" in
      -s) echo "adb: failed to install x.apk: Failure [INSTALL_FAILED_VERSION_DOWNGRADE: Downgrade detected]"; exit 1 ;;
    esac
    """)

    assert {:error, message} = Adb.install("phone1", "/tmp/x.apk")
    assert message =~ "would delete the phone's results"
    assert File.read!(log) == "-s phone1 install -r /tmp/x.apk\n"
  end

  test "which build a phone has, from dumpsys", %{dir: dir} do
    fake_adb(dir, """
    printf 'Packages:\n  Package [com.cbishopvelti.beep] (abc):\n    versionCode=28745123 minSdk=26 targetSdk=36\n    versionName=0.1.0\n'
    """)

    assert Adb.installed_version("phone1") == {:ok, %{code: 28_745_123, name: "0.1.0"}}

    fake_adb(dir, ~s(echo "Unable to find package: com.cbishopvelti.beep"))
    assert Adb.installed_version("phone1") == {:ok, nil}
  end
end
