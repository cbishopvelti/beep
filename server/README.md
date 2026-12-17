# Beep server

A small server for Beep Test: an account, the phone app's results synced to it (and between
phones), and the phone app's versions, built from this repo's branches and installed on phones
over adb. Elixir, Phoenix and [Hologram](https://hologram.page), with
[bdb](https://github.com/cbishopvelti/bdb) embedded as the database, set up like blink's `web/`.

| Page | What |
| --- | --- |
| **Results** (`/`) | Every result the account's phones synced: score (and the recorded one when it was edited), when, the course and speeds, distance, time, heart rate, the note. Delete deletes it on the phones too. Updates live. |
| **Phones** (`/devices`) | **Link a phone**: a QR code to scan with the phone app's Technical settings → Server → **Scan QR code** (or the phone's camera: it opens `/link/<code>`, which opens the app), and the same code with this server's address to type in there instead. The phones signed in, with Unlink. |
| **Apps** (`/apps`) | The phone app's versions. Only for the first account, and only opened on the computer the server runs on. |
| **Account** | Email and password. |

## Running it

You need Elixir 1.19+ on OTP 28 (Hologram's minimum), inotify-tools on Linux, and bdb checked out
next to this repo (`../bdb`, which the phone app's build needs too):

```sh
git clone git@github.com:cbishopvelti/bdb.git ../bdb   # once, beside the beep checkout
cd server
mix setup          # deps, esbuild and Tailwind
iex -S mix holo    # http://localhost:2022
```

Or let [clawswap](https://github.com/cbishopvelti/clawswap) run it: `clawswap up` from the repo
root (`clawswap.exs`) clones bdb if it's missing (`bin/ensure-bdb`), runs `mix setup`, and starts
the server in a zellij or tmux session; `clawswap switch <branch or PR>` moves the checkout to
another branch and restarts it. While clawswap runs it, the server's pages have a bar at the bottom
with the branch, **Branches** (clawswap's page, http://localhost:27390/p/beep) and **Pull**
(`priv/static/dev/clawswap.js`; `CLAWSWAP_URL=` turns it off). It uses port 2022.

Open it and **Register**: the first account can always register, and it's the one the Apps page
is for. After that registration is closed unless `BEEP_OPEN_REGISTRATION=1`. Data is kept in
`server/priv/bdb/dev`.

To use it from the phone, the phone has to reach the computer: on the same Wi-Fi, the Phones
page gives the computer's address on the network (`http://192.168.x.y:2022`). Then in the phone
app: **Technical settings → Server**, **Scan QR code** and point it at **Link a phone**'s QR code (or type in the address and the code beside it, then **Sign in**).

Settings (environment variables):

| Variable | |
| --- | --- |
| `PORT` | The port, 2022. |
| `BEEP_OPEN_REGISTRATION` | `1`: anyone may register. |
| `BEEP_SYNC_URL` | Where phones open the sync link, if not `ws(s)://<this address>/v1/ws`. |
| `BEEP_APK_DIR` | Where the phone app's versions are kept (`server/tmp/apks`). |
| `BEEP_REPO` | The beep checkout builds fetch into (this one). |
| `BEEP_BDB` | The bdb checkout builds use (`../bdb` beside `BEEP_REPO`). |
| `BEEP_RUST_TARGETS` | The ABIs a build makes, `arm64-v8a` (a phone's); add `x86_64` for an emulator. |
| `ANDROID_HOME`, `ANDROID_NDK_HOME`, `JAVA_HOME` | The SDK, NDK and JDK 17. Found in `~/Android/Sdk` and `~/.local/share/blink/jdk-17` when not set; without `ANDROID_NDK_HOME`, Gradle uses the NDK the app names. |
| `ADB` | adb, if not on the PATH or in the SDK. `BEEP_ADB=0` turns adb off. |

Production (`MIX_ENV=prod mix phx.server`) also needs `SECRET_KEY_BASE` and `BDB_DATA_DIR`.

## The phone app's versions (Apps page)

- **Build**: pick a branch (List branches asks `origin`). The server fetches it into `BEEP_REPO`,
  checks it out in a worktree of its own (`server/tmp/apk-build`, kept so Gradle and Cargo reuse
  what they built), and runs `./gradlew assembleDebug -PrustTargets=arm64-v8a`. The APK is kept
  as a version with its versionCode, branch, commit and the watch app it carries. Your other
  checkouts are left alone.
- **Upload** an APK built elsewhere (a GitHub run's artifact).
- **Phones**: the phones adb sees on this computer, each with the version it has. **Install
  newest** or **Install on <phone>** runs `adb install -r`. A version older than the phone's is
  refused, never forced: installing it would mean uninstalling, which deletes the phone's
  results. Wireless debugging: pair with the QR code or the pairing code, then connect; the
  phone's address is remembered for next time.

## Sync

The phone keeps its results in files, as before; a bdb CRDT replica beside them holds the
`results` table (`priv/client_schema/001_results.sql`, which the server's migration and the phone
both run), and the hub here (`/v1/ws`, `BeepWeb.SyncSocket`) merges it with the server's, each
column last-writer-wins. A row is keyed by the account and the result's log name
(`Beep.Results.id/2`, `server::result_id` on the phone), so the same result from two phones is
one row. The phone syncs when the app opens, on a pull to sync, after a result comes in or
changes, and on Sync now. The phone side is `android/src/server.rs`.

Phones sign in with a code from the Phones page or the account's email and password, and get a
device key; each sync trades it for a 15-minute token. Unlink on the Phones page signs the phone
out at its next sync. Row policies keep each account to its own rows.

## Checks

```sh
mix format --check-formatted && mix compile --warnings-as-errors && mix test
```

The phone and the server together (two phones syncing through a running server, from
`android/`): `BEEP_E2E_SERVER=http://localhost:2022 BEEP_E2E_EMAIL=… BEEP_E2E_PASSWORD=… cargo
test --test server_sync`.
