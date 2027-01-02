# Beep server

A small server for Beep Test: an account, the phone app's results synced to it (and between
phones), and the phone app's versions, built from this repo's branches and installed on phones
over adb. Elixir, Phoenix and [Hologram](https://hologram.page), with
[bdb](https://github.com/cbishopvelti/bdb) embedded as the database, set up like blink's `web/`.

| Page | What |
| --- | --- |
| **Results** (`/`) | Every result the account's phones synced: score (and the recorded one when it was edited), when, the course and speeds, distance, time, heart rate, the note. Delete deletes it on the phones too. Updates live.. With more than one test type, the phone's filter above them: **All** and a chip a test type (course, speeds and treadmill setting) in its dots' colour, as many lit as you pick. |
| **Graph** (`/graph`) | The results over time, a dot a result, coloured by test type, as the phone's Progress page. Chips pick what it goes up by: **Level** (7.5 of 10 is halfway up level 7; interval training has none), **Levels** (how many were completed, or intervals), **Time** (how long it took, in minutes), or a heart rate, the **Average** of all of it, the **Hard part**'s (interval training's hard parts alone, from its log; a beep test's own average) or the **Max**, with a dotted line where each heart rate zone begins once the phone has said the maximum in its Settings. The same filter (its picks are shared with Results), and the dates: **1 month** to **All time**, or any **From** and **To**. Click a dot for that result. Results that would lie over one another share a dot, a slice each: in their types' colours, with a line between two of the same type; click it for all of them. |
| **Heart rate** (`/heart`) | Each result's heart rate from its start, all in one chart: the newest the solid line, each older one a little fainter. **Levels** draws each test by level instead of by time, every level the same width, so tests with different timings line up level by level. The same test type filter as Results and Graph (its picks shared with them); a slider and a box for how many of the newest to show. The lines are red, or each its type's colour when more than one type shows. Pick a result under the chart to bring its line forward. Readings under 50% confidence are left out, as on the phone, unless asked for. Updates live. |
| **Phones** (`/devices`) | **Link a phone**: a QR code to scan with the phone app's **Servers** → **Scan QR code** (or the phone's camera: it opens `/link/<code>`, which opens the app), and the same code with this server's address to type in there instead. The phones signed in, with Unlink. For the first account, opened on the computer the server runs on (or its local network), also the phone app built from this checkout and installing it on phones with adb (it was the Apps page). |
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

Open it and **Register**: the first account can always register, and it's the one the Phones
page shows the phone app's build and adb to. After that registration is closed unless `BEEP_OPEN_REGISTRATION=1`. Data is kept in
`server/priv/bdb/dev`.

To use it from the phone, the phone has to reach the computer: on the same Wi-Fi, the Phones
page gives the computer's address on the network (`http://192.168.x.y:2022`). Then in the phone
app: **Servers**, **Scan QR code** and point it at **Link a phone**'s QR code (or **Add a server** with the address, then type the code beside it and **Sign in**).

Settings (environment variables):

| Variable | |
| --- | --- |
| `PORT` | The port, 2022. |
| `BEEP_OPEN_REGISTRATION` | `1`: anyone may register. |
| `BEEP_SYNC_URL` | Where phones open the sync link, if not `ws(s)://<this address>/v1/ws`. |
| `BEEP_REPO` | The beep checkout whose build of the phone app the Phones page offers (in dev, this one). |
| `BEEP_ANDROID_TARGETS` | For `bin/ensure-android-apk`: the ABIs it builds, `arm64-v8a` (a phone's); add `x86_64` for an emulator. `BEEP_ANDROID_BUILD=0` turns the build off. |
| `ANDROID_HOME`, `JAVA_HOME` | For `bin/ensure-android-apk`: the SDK and JDK 17. Found in `~/Android/Sdk` and `~/.local/share/blink/jdk-17` when not set. |
| `ADB` | adb, if not on the PATH or in the SDK. |
| `BEEP_ADB` | `0`: no adb, and the Phones page leaves out its phones on this computer. That is the default in production, where `1` turns it on. |

Production (`MIX_ENV=prod mix phx.server`) also needs `SECRET_KEY_BASE` and `BDB_DATA_DIR`.

## The phone app (Phones page)

- **Phone app**: the one build the page has is the checkout's own, made by
  `bin/ensure-android-apk` (`./gradlew assembleDebug -PrustTargets=arm64-v8a` in `android/`, when
  the APK is missing or older than what it's built from). clawswap runs that on `up` and after
  every switch and pull (`clawswap.exs`), so the build follows the branch the checkout is on;
  run it yourself after a change that isn't committed. The page shows the build's version
  (`0.1.185`: the last part is the build number, `android/tools/build-number`), when it was
  built, the branch and commit, the watch app it carries, and Download. It says so when the
  checkout has moved on since, and why when the last run didn't build (no Android SDK, say, or
  a build that failed: `android/app/build/beep-apk.log`). Phones hear of this build as they sync,
  with the fingerprint of its code (`android/tools/code-id`), so the app's Status page can say when
  it's the same as the one on the phone.
- **Phones**: the phones adb sees on this computer, each with the version it has.
  **Install** or **Update** runs `adb install -r`. A build older than the phone's is refused,
  never forced: installing it would mean uninstalling, which deletes the phone's results.
  Wireless debugging: pair with the QR code or the pairing code, then connect; the phone's
  address is remembered for next time.

## Sync

The phone keeps its results in files, as before; a bdb CRDT replica beside them holds the
`results` table (`priv/client_schema/001_results.sql`, which the server's migration and the phone
both run), and the hub here (`/v1/ws`, `BeepWeb.SyncSocket`) merges it with the server's, each
column last-writer-wins. A row is keyed by the account and the result's log name
(`Beep.Results.id/2`, `server::result_id` on the phone), so the same result from two phones is
one row. The phone syncs when the app opens, on a pull to sync, after a result comes in or
changes, after the heart rates in its Settings change, and on Sync now. Each sync also says the
maximum heart rate in the phone's Settings, with the token it asks for (`"max_heart_rate"`): the
Heart rate page's zones are worked out from it. The phone side is `android/src/server.rs`.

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
