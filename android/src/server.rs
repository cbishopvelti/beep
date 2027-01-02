//! Syncing results with a Beep server (`server/` in this repo), when the
//! phone is signed in to one (the Servers page, `ui/server.rs`).
//!
//! The results stay plain files ([`crate::store`]); a bdb CRDT client
//! replica beside them (`server-db/`) holds the server's `results` table
//! (`server/priv/client_schema/001_results.sql`), and the hub on the
//! server's `/v1/ws` merges it with the server's, column by column, last
//! writer winning. A sync ([`sync`]) goes:
//!
//! 1. **Up.** What changed on the phone since the last sync goes into the
//!    replica: new results (with their logs once they're all here), edited
//!    scores, notes, deletes. Only a result the phone has a tombstone for
//!    was deleted here ([`Store::delete`]): a row that's just missing (a
//!    `results.json` that doesn't read, an entry from a newer app) is left
//!    alone, and comes down again at step 3 if it can.
//! 2. **The hub.** A link that reconciles both ways and hangs up.
//! 3. **Down.** What came down goes into the store: results from another
//!    phone (or after a reinstall), edits, notes, logs the phone hasn't got,
//!    and deletes (from another phone or the website). A delete of a
//!    watch's result also deletes it on the watch, as one made here does.
//!    A score or note changed on the phone since the two last agreed
//!    ([`Agreed`]) stays, and goes up at the next sync.
//!
//! If a sync stops between 2 and 3 (the app closed, the link lost), the
//! next one does 3 first (`dirty` in `server.json`), so what came down
//! isn't overwritten by what the phone had before it.
//!
//! The phone keeps a list of servers ([`servers`]) and syncs with the one
//! in use ([`use_server`]). Signing in to one takes a code from its Phones
//! page, typed in or read from its QR code ([`parse_link`]), (or the
//! account's email and password) and keeps a device key for it in
//! `server.json`, so switching back to it needs no new code; each sync
//! trades the key for a 15-minute token ([`token`]). A refused key means the
//! phone was unlinked on the website: it signs out. Signing out leaves the
//! phone's results as they are.

use crate::store::{Entry, LogState, Store, TestResult};
use crate::tables::Score;
use bdb::crdt::{HubClient, LinkStatus, Mode, SessionOptions};
use bdb::{Config, Db, NodeRole, ReplicaOptions};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The tables the phone syncs, as the server makes them.
const SCHEMA: &str = include_str!("../../server/priv/client_schema/001_results.sql");
/// The tables the hub link carries.
const SYNCED: &[&str] = &["results"];
/// The Android package the server's Phones page names the app by.
const APP: &str = "com.cbishopvelti.beep";
/// How long one sync's link may take.
const ONCE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long [`sync_soon`] waits, so a burst of changes (a watch sync's
/// logs arriving) is one sync.
const SOON: Duration = Duration::from_secs(3);

pub type Id = [u8; 16];

/// A signed-in phone, as `server.json` keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    /// The server's address, `http://192.168.1.20:2022`.
    pub server: String,
    pub device_id: String,
    pub device_key: String,
    pub user_id: Id,
    pub email: String,
}

/// A sync token and where to use it.
#[derive(Debug, Clone)]
pub struct Token {
    pub token: String,
    pub ws_url: String,
    /// The phone app build the server offers, as it said it
    /// ([`ServerApp`]), kept in `server.json` as `app`.
    pub app: Option<Value>,
}

/// The phone app build a server offers (its Phones page's), as it says with
/// each sync token (`Beep.Apps.for_phones/0`).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerApp {
    /// "0.1.185".
    pub version: String,
    /// When it was built, Unix seconds (0 when it didn't say).
    pub built: i64,
    /// The watch app it carries, "0.0.21".
    pub watch: Option<String>,
    /// The fingerprint of the code it was built from ([`crate::CODE`]'s);
    /// None from a server, or for a build, from before there was one.
    pub code: Option<String>,
}

/// A [`ServerApp`] from what the server said (`{"version", "built",
/// "watch", "code"}`); None without a version.
pub fn server_app(v: &Value) -> Option<ServerApp> {
    Some(ServerApp {
        version: v.get("version")?.as_str()?.to_string(),
        built: v.get("built").and_then(Value::as_i64).unwrap_or(0),
        watch: v.get("watch").and_then(Value::as_str).map(str::to_string),
        code: v
            .get("code")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .map(str::to_string),
    })
}

/// What went wrong talking to the server.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The server said no: a wrong code or password, or this phone was
    /// signed out on the website.
    Refused(String),
    /// The server couldn't be reached, or answered something unexpected.
    Network(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Refused(m) | Failure::Network(m) => write!(f, "{m}"),
        }
    }
}

pub type Outcome<T> = Result<T, Failure>;

/// The row id of the result whose log is `f`, for the account `owner`:
/// the first 16 bytes of SHA-256 over `beep-result:<owner>:<f>` as a
/// version 8 UUID, as the server makes it (`Beep.Results.id/2`), so the
/// same result from two phones is one row.
pub fn result_id(owner: &Id, f: &str) -> Id {
    let owner = uuid::Uuid::from_bytes(*owner).hyphenated().to_string();
    let hash = Sha256::digest(format!("beep-result:{owner}:{f}").as_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&hash[..16]);
    id[6] = (id[6] & 0x0f) | 0x80;
    id[8] = (id[8] & 0x3f) | 0x80;
    id
}

// --- The server's API --------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

/// `server` without a trailing slash, with `http://` when no scheme was
/// typed for a computer on this network (where the server runs without
/// TLS: a private address, localhost, a `.local` name or a bare computer
/// name), else `https://`.
pub fn normalize_server(server: &str) -> String {
    let s = server.trim().trim_end_matches('/');
    if s.is_empty() || s.contains("://") {
        s.to_string()
    } else if on_this_network(s) {
        format!("http://{s}")
    } else {
        format!("https://{s}")
    }
}

fn on_this_network(address: &str) -> bool {
    let authority = address.split('/').next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    let host = host.to_ascii_lowercase();
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        let [a, b, ..] = ip.octets();
        return ip.is_loopback()
            || ip.is_private()
            || ip.is_link_local()
            || (a == 100 && (64..128).contains(&b));
    }
    if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() {
        let first = ip.segments()[0];
        return ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80;
    }
    host == "localhost" || host.ends_with(".local") || (!host.is_empty() && !host.contains('.'))
}

/// A Phones page QR code's server and code: the QR code's own
/// `<server>/link/<code>` (read by the app's scanner), or the
/// `beep://link?code=..&server=..` that its page opens the app with when
/// the phone's camera read it. `None` for anything else.
pub fn parse_link(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        let (server, code) = url.rsplit_once("/link/")?;
        let code = code.trim_end_matches('/');
        let ok = !code.is_empty()
            && !server.ends_with(':')
            && !server.ends_with('/')
            && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        return ok.then(|| (server.to_string(), code.to_string()));
    }
    let query = url.strip_prefix("beep://link?")?;
    let (mut code, mut server) = (None, None);
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        match k {
            "code" => code = Some(percent_decode(v)),
            "server" => server = Some(percent_decode(v)),
            _ => {}
        }
    }
    let (server, code) = (server?, code?);
    let ok = (server.starts_with("http://") || server.starts_with("https://")) && !code.is_empty();
    ok.then_some((server, code))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                match std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A QR code read by the app's scanner, or the link its page opened the
/// app with, waiting for the UI to take it ([`take_link`]).
static PENDING_LINK: Mutex<Option<(String, From)>> = Mutex::new(None);

/// Where a sign-in link came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// The app's own scanner: the user asked for it.
    Scanner,
    /// A link that opened the app. Any web page can have one, so the UI
    /// asks before it signs in with it.
    Link,
}

/// Keeps what a QR code held for the UI, which signs in with it (asking
/// first, for a link) when it next draws.
pub fn set_pending_link(url: &str, from: From) {
    *PENDING_LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some((url.to_string(), from));
    crate::platform::changed();
}

/// A sign-in link's server (its address) and code, or `None` when it
/// wasn't a Beep sign-in code, and where it came from.
pub type Link = (Option<(String, String)>, From);

/// The link waiting to be used, taken (so it's used once).
pub fn take_link() -> Option<Link> {
    let (url, from) = PENDING_LINK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()?;
    Some((parse_link(&url), from))
}

/// The host (and port) of a normalized address, for messages.
pub fn host_of(base: &str) -> String {
    let rest = base.split_once("://").map_or(base, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest).to_string()
}

/// POSTs `body` (with the app and its version added, which the Phones
/// page shows) to the server's `path`. A 401 is [`Failure::Refused`] with
/// the server's words.
fn post(server: &str, path: &str, mut body: Value) -> Outcome<Value> {
    body["app"] = json!(APP);
    body["app_version"] = json!(crate::VERSION);
    let base = normalize_server(server);
    if base.is_empty() {
        return Err(Failure::Network("Type the server's address.".into()));
    }
    let host = host_of(&base);
    let mut resp = agent()
        .post(&format!("{base}{path}"))
        .send_json(body)
        .map_err(|e| Failure::Network(unreachable(&host, &e)))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        return Err(Failure::Network(format!(
            "{host} answered (HTTP {status}), but not as a Beep server. Check the address."
        )));
    };
    if status == 401 {
        let m = json["error"].as_str().unwrap_or("Refused.");
        return Err(Failure::Refused(m.to_string()));
    }
    if !(200..300).contains(&status) {
        return Err(Failure::Network(match json["error"].as_str() {
            Some(e) => format!("{host} said: {e}"),
            None => format!("{host} had a problem (HTTP {status}). Try again in a minute."),
        }));
    }
    Ok(json)
}

fn unreachable(host: &str, e: &ureq::Error) -> String {
    use ureq::Error as E;
    match e {
        E::HostNotFound => format!("Can't reach {host}: no such address. Check it."),
        E::ConnectionFailed => format!(
            "Can't reach {host}: nothing answered. Check the address, and that the server is running."
        ),
        E::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => format!(
            "Can't reach {host}: nothing answered. Check the address, and that the server is running."
        ),
        E::Timeout(_) => format!("Can't reach {host}: it didn't answer in time."),
        _ => format!("Can't reach {host}: {e}"),
    }
}

fn str_field(v: &Value, k: &str) -> Outcome<String> {
    v[k].as_str()
        .map(str::to_string)
        .ok_or_else(|| Failure::Network(format!("The server's answer had no {k}.")))
}

fn account(server: &str, v: &Value) -> Outcome<Account> {
    let user = str_field(v, "user_id")?;
    let user_id = *uuid::Uuid::parse_str(&user)
        .map_err(|_| Failure::Network("The server's answer had a bad user_id.".into()))?
        .as_bytes();
    Ok(Account {
        server: normalize_server(server),
        device_id: str_field(v, "device_id")?,
        device_key: str_field(v, "device_key")?,
        user_id,
        email: str_field(v, "email")?,
    })
}

/// Signs in with a code from the server's Phones page.
pub fn sign_in_with_code(server: &str, code: &str, name: &str) -> Outcome<Account> {
    let v = post(
        server,
        "/api/devices/code",
        json!({"code": code.trim(), "name": name}),
    )?;
    account(server, &v)
}

/// Signs in with the account's email and password.
pub fn sign_in_with_password(
    server: &str,
    email: &str,
    password: &str,
    name: &str,
) -> Outcome<Account> {
    let v = post(
        server,
        "/api/devices/password",
        json!({"email": email.trim(), "password": password, "name": name}),
    )?;
    account(server, &v)
}

/// A fresh sync token. [`Failure::Refused`]: the server no longer takes
/// this phone's key (unlinked on the website). `max_hr` is the maximum heart
/// rate in Settings, which the website's zones go by: none says nothing of
/// it, and the server keeps what it has.
pub fn token(a: &Account, max_hr: Option<u32>) -> Outcome<Token> {
    let v = post(&a.server, "/api/devices/token", token_request(a, max_hr))?;
    let app = v.get("app").filter(|a| server_app(a).is_some()).cloned();
    Ok(Token {
        token: str_field(&v, "token")?,
        ws_url: str_field(&v, "ws_url")?,
        app,
    })
}

fn token_request(a: &Account, max_hr: Option<u32>) -> Value {
    let mut body = json!({"device_id": a.device_id, "device_key": a.device_key});
    if let Some(max) = max_hr {
        body["max_heart_rate"] = json!(max);
    }
    body
}

// --- Updating the app from the server ------------------------------------

/// How the Status page's Update (the server's build, installed over this
/// one) is going.
#[derive(Debug, Clone, PartialEq)]
pub enum AppUpdate {
    Idle,
    /// Fetching the server's build, `version`.
    Downloading {
        version: String,
    },
    /// Downloaded and handed to Android's installer, which asks the user.
    Installing {
        version: String,
    },
    Failed(String),
}

static APP_UPDATE: Mutex<AppUpdate> = Mutex::new(AppUpdate::Idle);

/// How the Update is going.
pub fn app_update() -> AppUpdate {
    APP_UPDATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_app_update(u: AppUpdate) {
    *APP_UPDATE.lock().unwrap_or_else(|e| e.into_inner()) = u;
    crate::platform::changed();
}

/// Fetches the server in use's build of this app (`version`, as its token
/// said) on a thread of its own, into `updates/` in the store, and hands it
/// to Android's installer ([`crate::platform::install_apk`]). Nothing while
/// one is on its way.
pub fn update_app(store: &Arc<Store>, version: &str) {
    if matches!(app_update(), AppUpdate::Downloading { .. }) {
        return;
    }
    let Some(acct) = load(store) else {
        set_app_update(AppUpdate::Failed("Sign in to the server first.".into()));
        return;
    };
    let version = version.to_string();
    set_app_update(AppUpdate::Downloading {
        version: version.clone(),
    });
    let dir = store.dir().join("updates");
    let spawned = std::thread::Builder::new()
        .name("beep-update".into())
        .spawn(move || {
            let out = download_apk(&acct, &dir)
                .and_then(|path| crate::platform::install_apk(&path).map(|()| path));
            set_app_update(match out {
                Ok(_) => AppUpdate::Installing { version },
                Err(e) => {
                    log::info!("server: update failed: {e}");
                    AppUpdate::Failed(e)
                }
            });
        });
    if let Err(e) = spawned {
        set_app_update(AppUpdate::Failed(format!(
            "Couldn't start the download ({e})."
        )));
    }
}

/// Downloads the server's build to `dir/beep.apk` (what was there before
/// goes), for a signed-in phone (`POST /api/devices/apk`).
pub fn download_apk(a: &Account, dir: &Path) -> Result<PathBuf, String> {
    let base = normalize_server(&a.server);
    let host = host_of(&base);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into();
    let mut resp = agent
        .post(&format!("{base}/api/devices/apk"))
        .send_json(json!({"device_id": a.device_id, "device_key": a.device_key}))
        .map_err(|e| unreachable(&host, &e))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let said = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_string));
        return Err(match said {
            Some(e) => format!("{host} said: {e}"),
            None => format!("{host} had a problem (HTTP {status})."),
        });
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Couldn't save it ({e})."))?;
    let path = dir.join("beep.apk");
    let part = dir.join("beep.apk.part");
    let mut file = std::fs::File::create(&part).map_err(|e| format!("Couldn't save it ({e})."))?;
    std::io::copy(&mut resp.body_mut().as_reader(), &mut file)
        .map_err(|e| format!("The download from {host} broke off ({e})."))?;
    std::fs::rename(&part, &path).map_err(|e| format!("Couldn't save it ({e})."))?;
    Ok(path)
}

// --- server.json ---------------------------------------------------------
//
// ```json
// {"servers":[{"id":1,"name":"Home","server":"http://192.168.1.20:2022",
//   "device_id":"..","device_key":"..","user_id":"..","email":"chris@example.com",
//   "synced_at":1765880000000,
//   "app":{"version":"0.1.185","built":1797413400,"watch":"0.0.21",
//          "code":"9c1f0a2b3c4d.5e6f708192a3"}}],
//  "use":1,"dirty":true}
// ```
//
// Each saved server keeps its own sign-in (`device_id` to `email`, only
// once signed in) and how its last sync went (`synced_at`, `error`,
// `signed_out`); `use` is the one the phone syncs with, and `dirty` is the
// replica's ([`sync`]). A file from before the list, one server's fields
// at the top, reads as a list of that one, in use.

fn state_path(store: &Store) -> PathBuf {
    store.dir().join("server.json")
}

/// The one server of a file from before the list, as the list's first.
fn migrate(s: &mut Map<String, Value>) {
    if s.contains_key("servers") {
        return;
    }
    let mut one = Map::new();
    for k in [
        "server",
        "device_id",
        "device_key",
        "user_id",
        "email",
        "synced_at",
        "error",
        "signed_out",
    ] {
        if let Some(v) = s.remove(k) {
            one.insert(k.into(), v);
        }
    }
    let had = one
        .get("server")
        .and_then(Value::as_str)
        .is_some_and(|a| !a.is_empty());
    if had {
        one.insert("id".into(), 1.into());
        one.insert("name".into(), "".into());
        s.insert("servers".into(), Value::Array(vec![Value::Object(one)]));
        s.insert("use".into(), 1.into());
    } else {
        s.insert("servers".into(), Value::Array(Vec::new()));
    }
}

fn read_state(store: &Store) -> Map<String, Value> {
    let mut s = std::fs::read(state_path(store))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    migrate(&mut s);
    s
}

fn change_state(store: &Store, change: impl FnOnce(&mut Map<String, Value>)) {
    let changed = crate::store::update_json(&state_path(store), |s| {
        migrate(s);
        change(s);
    });
    if let Err(e) = changed {
        log::error!("server: server.json: {e}");
    }
}

fn in_use_id(s: &Map<String, Value>) -> Option<u64> {
    s.get("use").and_then(Value::as_u64)
}

fn entries(s: &Map<String, Value>) -> impl Iterator<Item = &Map<String, Value>> {
    s.get("servers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

fn entry_id(e: &Map<String, Value>) -> Option<u64> {
    e.get("id").and_then(Value::as_u64)
}

fn entry(s: &Map<String, Value>, id: u64) -> Option<&Map<String, Value>> {
    entries(s).find(|e| entry_id(e) == Some(id))
}

fn entry_mut(s: &mut Map<String, Value>, id: u64) -> Option<&mut Map<String, Value>> {
    s.get_mut("servers")?
        .as_array_mut()?
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .find(|e| entry_id(e) == Some(id))
}

/// Changes the server in use's fields, if there is one.
fn change_in_use(store: &Store, change: impl FnOnce(&mut Map<String, Value>)) {
    change_state(store, |s| {
        if let Some(id) = in_use_id(s)
            && let Some(e) = entry_mut(s, id)
        {
            change(e);
        }
    });
}

/// The sign-in fields of a saved server, when it has them.
fn account_of(e: &Map<String, Value>) -> Option<Account> {
    let get = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
    let user_id = *uuid::Uuid::parse_str(&get("user_id")?).ok()?.as_bytes();
    Some(Account {
        server: get("server")?,
        device_id: get("device_id")?,
        device_key: get("device_key")?,
        user_id,
        email: get("email")?,
    })
}

const ACCOUNT_KEYS: [&str; 4] = ["device_id", "device_key", "user_id", "email"];

/// The account of the server in use, if the phone is signed in to it.
pub fn load(store: &Store) -> Option<Account> {
    let s = read_state(store);
    account_of(entry(&s, in_use_id(&s)?)?)
}

/// How the last sync went, for the Servers page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LastSync {
    /// When the last sync went through, ms since 1970.
    pub at: Option<i64>,
    /// Why the last one didn't, when it didn't.
    pub error: Option<String>,
    /// Why the phone isn't signed in any more (unlinked on the website).
    pub signed_out: Option<String>,
}

fn last_sync_of(e: &Map<String, Value>) -> LastSync {
    let text = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
    LastSync {
        at: e.get("synced_at").and_then(Value::as_i64),
        error: text("error"),
        signed_out: text("signed_out"),
    }
}

/// How the server in use's last sync went.
pub fn last_sync(store: &Store) -> LastSync {
    let s = read_state(store);
    in_use_id(&s)
        .and_then(|id| entry(&s, id))
        .map(last_sync_of)
        .unwrap_or_default()
}

/// A saved server, as the Servers page lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub id: u64,
    /// What the user called it ("" when they didn't).
    pub name: String,
    /// Its normalized address.
    pub server: String,
    /// Whom the phone is signed in to it as, if it is.
    pub email: Option<String>,
    /// The one the phone syncs with.
    pub in_use: bool,
    pub last: LastSync,
    /// The phone app build it offered at the last sync token.
    pub app: Option<ServerApp>,
}

impl Saved {
    /// Its name, or its host when it has none.
    pub fn title(&self) -> String {
        if self.name.trim().is_empty() {
            host_of(&self.server)
        } else {
            self.name.trim().to_string()
        }
    }
}

/// The saved servers, in the order they were added.
pub fn servers(store: &Store) -> Vec<Saved> {
    let s = read_state(store);
    let used = in_use_id(&s);
    entries(&s)
        .filter_map(|e| {
            let id = entry_id(e)?;
            let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            Some(Saved {
                id,
                name: text("name"),
                server: text("server"),
                email: account_of(e).map(|a| a.email),
                in_use: used == Some(id),
                last: last_sync_of(e),
                app: e.get("app").and_then(server_app),
            })
        })
        .collect()
}

/// Saves a server, and returns its id. The first one saved is put in use.
pub fn add(store: &Store, name: &str, address: &str) -> u64 {
    let mut id = 0;
    change_state(store, |s| {
        id = entries(s).filter_map(entry_id).max().unwrap_or(0) + 1;
        let first = entries(s).next().is_none();
        let e = json!({"id": id, "name": name.trim(), "server": normalize_server(address)});
        if let Some(list) = s.get_mut("servers").and_then(Value::as_array_mut) {
            list.push(e);
        }
        if first {
            s.insert("use".into(), id.into());
        }
    });
    crate::platform::changed();
    id
}

/// The saved server at `address`, or a new one there (a QR code's).
pub fn find_or_add(store: &Store, address: &str) -> u64 {
    let address = normalize_server(address);
    servers(store)
        .into_iter()
        .find(|s| s.server == address)
        .map_or_else(|| add(store, "", &address), |s| s.id)
}

/// Renames a saved server or changes its address. A sign-in stays: the
/// same server at a new address takes the same device key.
pub fn edit(store: &Store, id: u64, name: &str, address: &str) {
    change_state(store, |s| {
        if let Some(e) = entry_mut(s, id) {
            e.insert("name".into(), name.trim().into());
            e.insert("server".into(), normalize_server(address).into());
        }
    });
    crate::platform::changed();
}

/// Puts the saved server `id` in use: the replica starts empty for it
/// (what came down from the one before and isn't on the phone yet goes
/// onto the phone first), and it syncs now if the phone is signed in to it.
/// Waits for a sync that's running: the UI has [`use_server_soon`].
pub fn use_server(store: &Arc<Store>, id: u64) {
    {
        let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
        let s = read_state(store);
        if in_use_id(&s) == Some(id) || entry(&s, id).is_none() {
            return;
        }
        leave_in_use(store);
        change_state(store, |s| {
            s.insert("use".into(), id.into());
        });
    }
    crate::platform::changed();
    sync_soon(store);
}

/// The server Use was tapped on, while [`use_server_soon`] puts it in use.
static SWITCHING: Mutex<Option<u64>> = Mutex::new(None);

/// [`use_server`] on a thread of its own: a sync that's running, with a
/// server that may not answer, has to finish first. The last one tapped is
/// the one used.
pub fn use_server_soon(store: &Arc<Store>, id: u64) {
    let set = |to| {
        std::mem::replace(
            &mut *SWITCHING.lock().unwrap_or_else(|e| e.into_inner()),
            to,
        )
    };
    let waiting = set(Some(id)).is_some();
    crate::platform::changed();
    if waiting {
        return;
    }
    let store = store.clone();
    let spawned = std::thread::Builder::new()
        .name("server use".into())
        .spawn(move || {
            while let Some(id) = switching() {
                use_server(&store, id);
                let mut now = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
                if *now == Some(id) {
                    *now = None;
                }
            }
            crate::platform::changed();
        });
    if let Err(e) = spawned {
        log::error!("server: no thread to switch on: {e}");
        set(None);
    }
}

/// The server about to be put in use, while the one before finishes.
pub fn switching() -> Option<u64> {
    *SWITCHING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes the replica off the server in use, holding `SYNCING`: brings
/// down what came from it if a sync stopped halfway, then forgets its rows.
fn leave_in_use(store: &Store) {
    let s = read_state(store);
    let dirty = s.get("dirty") == Some(&Value::Bool(true));
    let Ok(db) = replica(store) else {
        return;
    };
    if dirty
        && let Some(a) = in_use_id(&s)
            .and_then(|id| entry(&s, id))
            .and_then(account_of)
        && let Err(e) = pull(store, &db, &a.user_id)
    {
        log::error!("server: bringing down the last sync: {e}");
    }
    if let Err(e) = forget_rows(&db) {
        log::error!("server: forgetting the replica's rows: {e}");
    }
    change_state(store, |s| {
        s.remove("dirty");
    });
}

/// Deletes a saved server: signs out of it (telling the server, if it
/// can), and if it was in use, none is after it. The phone's results stay.
pub fn delete(store: &Store, id: u64) {
    let s = read_state(store);
    let account = entry(&s, id).and_then(account_of);
    {
        let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
        if in_use_id(&s) == Some(id) {
            leave_in_use(store);
        }
        change_state(store, |s| {
            if in_use_id(s) == Some(id) {
                s.remove("use");
            }
            if let Some(list) = s.get_mut("servers").and_then(Value::as_array_mut) {
                list.retain(|e| e.get("id").and_then(Value::as_u64) != Some(id));
            }
        });
    }
    crate::platform::changed();
    if let Some(a) = account {
        tell_signed_out(&a);
    }
}

// --- The replica ---------------------------------------------------------

/// The replica, opened once per process (per store directory: the tests
/// open several).
static REPLICAS: Mutex<Vec<(PathBuf, Arc<Db>)>> = Mutex::new(Vec::new());

fn replica(store: &Store) -> bdb::Result<Arc<Db>> {
    let dir = store.dir().join("server-db");
    let mut open = REPLICAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, db)) = open.iter().find(|(d, _)| *d == dir) {
        return Ok(db.clone());
    }
    let config = Config::dir(path_str(&dir)).role(NodeRole::Replica(ReplicaOptions::new()));
    let db = Arc::new(Db::open(config)?);
    db.batch(SCHEMA)?;
    open.push((dir, db.clone()));
    Ok(db)
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Takes every row off the replica without deleting it anywhere else, and
/// gives the replica a new id (the hub ties one to an account).
fn forget_rows(db: &Db) -> bdb::Result<()> {
    let crdt = db.crdt()?;
    for table in SYNCED {
        for row in &db.query(format!("SELECT id FROM {table}"), ())? {
            let id: Id = row.get(0)?;
            crdt.forget_row(table, &[bdb::Value::Uuid(id)])?;
        }
    }
    crdt.reidentify()?;
    Ok(())
}

/// A row of the replica's `results`, without its log.
#[derive(Debug, Clone)]
struct Row {
    entry: String,
    edit: Option<Score>,
    note: String,
    has_log: bool,
    deleted: bool,
}

fn rows(db: &Db) -> bdb::Result<BTreeMap<String, Row>> {
    let mut out = BTreeMap::new();
    for r in &db.query(
        "SELECT f, entry, el, es, note, log IS NOT NULL, deleted FROM results",
        (),
    )? {
        let el: Option<i32> = r.get(2)?;
        let es: Option<i32> = r.get(3)?;
        let edit = match (el, es) {
            (Some(l), Some(s)) if l >= 0 && s >= 0 => Some(Score {
                level: l as u32,
                shuttle: s as u32,
            }),
            _ => None,
        };
        let note: Option<String> = r.get(4)?;
        out.insert(
            r.get::<String>(0)?,
            Row {
                entry: r.get(1)?,
                edit,
                note: note.unwrap_or_default(),
                has_log: r.get(5)?,
                deleted: r.get(6)?,
            },
        );
    }
    Ok(out)
}

fn edit_cols(edit: Option<Score>) -> (Option<i32>, Option<i32>) {
    match edit {
        Some(s) => (Some(s.level as i32), Some(s.shuttle as i32)),
        None => (None, None),
    }
}

fn none_if_empty(s: &str) -> Option<&str> {
    (!s.is_empty()).then_some(s)
}

/// The entry a row holds; `None` for one this app can't read.
fn row_entry(row: &str) -> Option<Entry> {
    serde_json::from_str::<Value>(row)
        .ok()
        .and_then(|v| Entry::from_value(&v))
}

/// The score and note the phone and the replica last agreed on for each
/// result, by its log's name: what a change on the phone is told from one
/// that came down by. Written once a step has made the two the same
/// (`server-agreed.json`, `{"<f>":{"el":8,"es":1,"note":"Windy"}}`, a
/// result with neither left out).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Agreed(BTreeMap<String, (Option<Score>, String)>);

impl Agreed {
    fn path(store: &Store) -> PathBuf {
        store.dir().join("server-agreed.json")
    }

    /// None read for a file that's missing or doesn't read: then a phone's
    /// own score or note stays.
    fn read(store: &Store) -> Agreed {
        let v = std::fs::read(Agreed::path(store))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let mut out = BTreeMap::new();
        for (f, r) in v.as_ref().and_then(Value::as_object).into_iter().flatten() {
            let n = |k: &str| r[k].as_u64().and_then(|n| u32::try_from(n).ok());
            let edit = n("el")
                .zip(n("es"))
                .map(|(level, shuttle)| Score { level, shuttle });
            let note = r["note"].as_str().unwrap_or_default().to_string();
            out.insert(f.clone(), (edit, note));
        }
        Agreed(out)
    }

    /// Keeps the replica's as agreed.
    fn write(store: &Store, rows: &BTreeMap<String, Row>) -> std::io::Result<()> {
        let mut all = Map::new();
        for (f, row) in rows {
            let mut r = Map::new();
            if let Some(e) = row.edit {
                r.insert("el".into(), e.level.into());
                r.insert("es".into(), e.shuttle.into());
            }
            if !row.note.is_empty() {
                r.insert("note".into(), row.note.clone().into());
            }
            if !row.deleted && !r.is_empty() {
                all.insert(f.clone(), Value::Object(r));
            }
        }
        crate::store::write_atomic(
            &Agreed::path(store),
            Value::Object(all).to_string().as_bytes(),
        )
    }

    /// Whether `f`'s edited score, now `edit`, is as last agreed.
    fn edit_is(&self, f: &str, edit: Option<Score>) -> bool {
        self.0.get(f).and_then(|(e, _)| *e) == edit
    }

    /// Whether `f`'s note, now `note`, is as last agreed.
    fn note_is(&self, f: &str, note: &str) -> bool {
        self.0.get(f).map_or("", |(_, n)| n.as_str()) == note
    }
}

/// What a sync did, for the log and the tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    /// Rows written to the replica (new, changed or deleted here).
    pub up: usize,
    /// Changes made to the phone's results from the server's.
    pub down: usize,
}

/// Step 1: the phone's changes into the replica.
fn push(store: &Store, db: &Db, owner: &Id) -> bdb::Result<usize> {
    let rows = rows(db)?;
    let results = store.results();
    let mut n = 0;
    for r in &results {
        let f = &r.entry.f;
        let entry = r.recorded_entry();
        let json = entry.json();
        let (el, es) = edit_cols(r.edit());
        let log = if r.log == LogState::Complete {
            store.log_text(f)
        } else {
            None
        };
        match rows.get(f) {
            None => {
                db.execute(
                    "INSERT INTO results (id, owner_id, f, t, entry, el, es, note, log, deleted)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, false)",
                    (
                        result_id(owner, f),
                        *owner,
                        f.as_str(),
                        entry.t,
                        json.to_string(),
                        el,
                        es,
                        none_if_empty(&r.note),
                        log.as_deref(),
                    ),
                )?;
                n += 1;
            }
            // Deleted elsewhere: it goes from here at step 3.
            Some(row) if row.deleted => {}
            Some(row) => {
                let id = result_id(owner, f);
                let mut changed = false;
                // (Read, not as text: a newer app's row may say more than
                // this one keeps.)
                if row_entry(&row.entry).as_ref() != Some(&entry) {
                    db.execute(
                        "UPDATE results SET entry = $2, t = $3 WHERE id = $1",
                        (id, json.to_string(), entry.t),
                    )?;
                    changed = true;
                }
                if row.edit != r.edit() {
                    db.execute(
                        "UPDATE results SET el = $2, es = $3 WHERE id = $1",
                        (id, el, es),
                    )?;
                    changed = true;
                }
                if row.note != r.note {
                    db.execute(
                        "UPDATE results SET note = $2 WHERE id = $1",
                        (id, none_if_empty(&r.note)),
                    )?;
                    changed = true;
                }
                if !row.has_log && log.is_some() {
                    db.execute(
                        "UPDATE results SET log = $2 WHERE id = $1",
                        (id, log.as_deref()),
                    )?;
                    changed = true;
                }
                n += usize::from(changed);
            }
        }
    }
    // Deleted here since the last sync (or not taken, having been deleted
    // before): only those the phone has a tombstone for, never a row it
    // just hasn't got.
    let tombstones = store.tombstones();
    let here: std::collections::BTreeSet<&str> =
        results.iter().map(|r| r.entry.f.as_str()).collect();
    for (f, row) in &rows {
        if !row.deleted && !here.contains(f.as_str()) && tombstones.contains_key(f) {
            db.execute(
                "UPDATE results SET deleted = true, log = NULL WHERE id = $1",
                (result_id(owner, f),),
            )?;
            n += 1;
        }
    }
    Ok(n)
}

/// Step 3: the server's changes into the store, but for a score or note
/// changed on the phone since the two last agreed.
fn pull(store: &Store, db: &Db, owner: &Id) -> Result<usize, String> {
    let rows = rows(db).map_err(|e| e.to_string())?;
    let here: BTreeMap<String, TestResult> = store
        .results()
        .into_iter()
        .map(|r| (r.entry.f.clone(), r))
        .collect();
    let tombstones = store.tombstones();
    let agreed = Agreed::read(store);
    let io = |e: std::io::Error| e.to_string();
    let mut n = 0;
    for (f, row) in &rows {
        let local = here.get(f);
        if row.deleted {
            if local.is_some() {
                store.delete(f).map_err(io)?;
                n += 1;
            }
            continue;
        }
        let log = || -> Result<Option<String>, String> {
            if !row.has_log {
                return Ok(None);
            }
            let r = db
                .query_opt(
                    "SELECT log FROM results WHERE id = $1",
                    (result_id(owner, f),),
                )
                .map_err(|e| e.to_string())?;
            match r {
                Some(r) => r.get::<Option<String>>(0).map_err(|e| e.to_string()),
                None => Ok(None),
            }
        };
        match local {
            Some(r) => {
                if row.edit != r.edit()
                    && agreed.edit_is(f, r.edit())
                    && store.edit(f, row.edit).map_err(io)?
                {
                    n += 1;
                }
                if row.note != r.note
                    && agreed.note_is(f, &r.note)
                    && store.set_note(f, &row.note).map_err(io)?
                {
                    n += 1;
                }
                if row.has_log
                    && r.log != LogState::Complete
                    && let Some(text) = log()?
                    && store.put_log(f, &text).map_err(io)?
                {
                    n += 1;
                }
            }
            None if tombstones.contains_key(f) => {}
            None => {
                let entry = row_entry(&row.entry).filter(|e| e.f == *f);
                let Some(entry) = entry else {
                    log::warn!("server: left out {f}: its entry doesn't read");
                    continue;
                };
                let text = log()?;
                if store
                    .add_synced(&entry, row.edit, &row.note, text.as_deref())
                    .map_err(io)?
                {
                    n += 1;
                }
            }
        }
    }
    Agreed::write(store, &rows).map_err(io)?;
    Ok(n)
}

/// Step 2: one link to the hub, reconciling both ways. True when it got
/// through.
fn exchange(db: &Db, t: &Token) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let link: HubClient = db
        .crdt()
        .and_then(|crdt| {
            crdt.hub_client(
                &t.ws_url,
                SessionOptions::initiator()
                    .mode(Mode::Once)
                    .tables(SYNCED.iter().copied()),
                t.token.clone(),
                move |e| {
                    use bdb::crdt::Event as E;
                    log::debug!("server: {e:?}");
                    match e {
                        E::AuthFailed { .. } => {
                            let _ = tx.send(Some("The server refused the sync token.".into()));
                        }
                        E::Rejected {
                            table,
                            code,
                            message,
                            ..
                        } => {
                            log::warn!(
                                "server: the hub refused a row of {table}: {code} {message}"
                            );
                            let _ =
                                tx.send(Some(format!("The server refused a result: {message}")));
                        }
                        _ => {}
                    }
                },
            )
        })
        .map_err(|e| format!("Can't reach {}: {e}", host_of(&t.ws_url)))?;
    let deadline = Instant::now() + ONCE_TIMEOUT;
    let mut error = None;
    let mut done = false;
    while Instant::now() < deadline {
        if let Ok(Some(e)) = rx.recv_timeout(Duration::from_millis(100)) {
            error = Some(e);
        }
        match link.status() {
            LinkStatus::Live => {
                done = true;
                break;
            }
            LinkStatus::Closed => {
                if let Some(e) = link.error() {
                    error.get_or_insert_with(|| e.to_string());
                } else {
                    done = true;
                }
                break;
            }
            _ => {}
        }
    }
    link.close();
    match (done, error) {
        (_, Some(e)) => Err(e),
        (true, None) => Ok(()),
        (false, None) => Err(format!(
            "{} didn't finish syncing in time.",
            host_of(&t.ws_url)
        )),
    }
}

/// Syncs the phone's results with the server, now, on this thread: up,
/// through the hub, down. `Ok` with nothing done when the phone isn't
/// signed in. Its outcome is kept for the Servers page ([`last_sync`]).
pub fn sync(store: &Store) -> Result<Report, String> {
    let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(acct) = load(store) else {
        return Ok(Report::default());
    };
    let out = sync_as(store, &acct);
    match &out {
        Ok(report) => {
            log::info!("server: synced ({} up, {} down)", report.up, report.down);
            change_in_use(store, |s| {
                s.insert("synced_at".into(), crate::platform::now_ms().into());
                s.remove("error");
            });
            if report.down > 0 {
                crate::platform::changed();
            }
        }
        Err(e) => {
            log::info!("server: sync failed: {e}");
            change_in_use(store, |s| {
                s.insert("error".into(), e.clone().into());
            });
        }
    }
    crate::platform::changed();
    out
}

fn sync_as(store: &Store, acct: &Account) -> Result<Report, String> {
    let db = replica(store).map_err(|e| e.to_string())?;
    let mut report = Report::default();
    let dirty = read_state(store).get("dirty") == Some(&Value::Bool(true));
    if dirty {
        report.down += pull(store, &db, &acct.user_id)?;
        change_state(store, |s| {
            s.remove("dirty");
        });
    }
    report.up = push(store, &db, &acct.user_id).map_err(|e| e.to_string())?;
    let now = rows(&db).map_err(|e| e.to_string())?;
    Agreed::write(store, &now).map_err(|e| e.to_string())?;
    let t = match token(acct, crate::heart::load(store).max) {
        Ok(t) => t,
        Err(Failure::Refused(why)) => {
            signed_out_by_server(store, &why);
            return Err(why);
        }
        Err(Failure::Network(e)) => return Err(e),
    };
    // The build it offers now, or none.
    change_in_use(store, |s| match &t.app {
        Some(a) => {
            s.insert("app".into(), a.clone());
        }
        None => {
            s.remove("app");
        }
    });
    change_state(store, |s| {
        s.insert("dirty".into(), true.into());
    });
    exchange(&db, &t)?;
    report.down += pull(store, &db, &acct.user_id)?;
    change_state(store, |s| {
        s.remove("dirty");
    });
    Ok(report)
}

/// One sync at a time.
static SYNCING: Mutex<()> = Mutex::new(());
static BUSY: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);

/// Syncs on a thread of its own in a moment, if the phone is signed in:
/// the app opened, a pull to sync, a result came in or changed, or the
/// heart rates in Settings did. Calls
/// while one is waiting or running make one more after it.
pub fn sync_soon(store: &Arc<Store>) {
    if load(store).is_none() {
        return;
    }
    AGAIN.store(true, Ordering::SeqCst);
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::platform::changed();
    let store = store.clone();
    let spawned = std::thread::Builder::new()
        .name("server sync".into())
        .spawn(move || {
            loop {
                std::thread::sleep(SOON);
                AGAIN.store(false, Ordering::SeqCst);
                let _ = sync(&store);
                if !AGAIN.load(Ordering::SeqCst) {
                    BUSY.store(false, Ordering::SeqCst);
                    // A call between the check and here found it busy.
                    if !AGAIN.load(Ordering::SeqCst) || BUSY.swap(true, Ordering::SeqCst) {
                        break;
                    }
                }
            }
            crate::platform::changed();
        });
    if let Err(e) = spawned {
        log::error!("server: no sync thread: {e}");
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Whether a sync is waiting or running.
pub fn syncing() -> bool {
    BUSY.load(Ordering::SeqCst)
}

// --- Signing in and out ---------------------------------------------------

/// Keeps the account signed in to on the saved server `id` and puts it in
/// use: the replica starts empty for it (rows of the server in use before
/// go, without deleting them anywhere).
pub fn signed_in(store: &Store, id: u64, a: &Account) -> Result<(), String> {
    let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
    leave_in_use(store);
    let user = uuid::Uuid::from_bytes(a.user_id).to_string();
    change_state(store, |s| {
        if let Some(e) = entry_mut(s, id) {
            for k in ["synced_at", "error", "signed_out"] {
                e.remove(k);
            }
            e.insert("server".into(), a.server.clone().into());
            e.insert("device_id".into(), a.device_id.clone().into());
            e.insert("device_key".into(), a.device_key.clone().into());
            e.insert("user_id".into(), user.into());
            e.insert("email".into(), a.email.clone().into());
            s.insert("use".into(), id.into());
        }
    });
    Ok(())
}

/// Tells the server the phone signed out (if it can).
fn tell_signed_out(a: &Account) {
    let _ = post(
        &a.server,
        "/api/devices/sign-out",
        json!({"device_id": a.device_id, "device_key": a.device_key}),
    );
}

/// Signs out of the server in use: tells the server (if it can), and
/// forgets the account and the replica's rows. The phone's results stay,
/// and so does the server, in the list.
pub fn sign_out(store: &Store) {
    if let Some(a) = load(store) {
        tell_signed_out(&a);
    }
    forget(store, None);
}

fn signed_out_by_server(store: &Store, why: &str) {
    log::info!("server: signed out by the server: {why}");
    forget(store, Some(why));
}

fn forget(store: &Store, why: Option<&str>) {
    let _one = SYNCING.try_lock();
    if let Ok(db) = replica(store)
        && let Err(e) = forget_rows(&db)
    {
        log::error!("server: forgetting the replica's rows: {e}");
    }
    change_state(store, |s| {
        s.remove("dirty");
    });
    change_in_use(store, |e| {
        for k in ACCOUNT_KEYS
            .iter()
            .chain(&["synced_at", "error", "signed_out"])
        {
            e.remove(*k);
        }
        if let Some(why) = why {
            e.insert("signed_out".into(), why.into());
        }
    });
    crate::platform::changed();
}

/// Where a sign-in started from the Servers page is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SignIn {
    #[default]
    Idle,
    Busy,
    Failed(String),
}

/// The last sign-in's state, and the saved server it was to.
static SIGN_IN: Mutex<(Option<u64>, SignIn)> = Mutex::new((None, SignIn::Idle));

/// The last sign-in's state, and the saved server it was to.
pub fn sign_in_state() -> (Option<u64>, SignIn) {
    SIGN_IN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_sign_in(id: u64, s: SignIn) {
    *SIGN_IN.lock().unwrap_or_else(|e| e.into_inner()) = (Some(id), s);
    crate::platform::changed();
}

/// Forgets how the last sign-in went (a new one is about to start, or the
/// form it was for is shut).
pub fn clear_sign_in() {
    let mut s = SIGN_IN.lock().unwrap_or_else(|e| e.into_inner());
    if s.1 != SignIn::Busy {
        *s = (None, SignIn::Idle);
    }
}

/// How the form signs in.
#[derive(Debug, Clone)]
pub enum Credentials {
    Code(String),
    Password { email: String, password: String },
}

/// Signs in to the saved server `id` on a thread of its own (the form's
/// Sign in, or a QR code), puts it in use, then syncs.
pub fn start_sign_in(store: &Arc<Store>, id: u64, how: Credentials) {
    if sign_in_state().1 == SignIn::Busy {
        return;
    }
    let Some(saved) = servers(store).into_iter().find(|s| s.id == id) else {
        return;
    };
    set_sign_in(id, SignIn::Busy);
    let server = saved.server;
    let store = store.clone();
    let spawned = std::thread::Builder::new()
        .name("server sign in".into())
        .spawn(move || {
            let name = crate::platform::device_name();
            let a = match how {
                Credentials::Code(code) => sign_in_with_code(&server, &code, &name),
                Credentials::Password { email, password } => {
                    sign_in_with_password(&server, &email, &password, &name)
                }
            };
            match a.map_err(|e| e.to_string()).and_then(|a| {
                signed_in(&store, id, &a)?;
                Ok(a)
            }) {
                Ok(_) => {
                    set_sign_in(id, SignIn::Idle);
                    sync_soon(&store);
                }
                Err(e) => set_sign_in(id, SignIn::Failed(e)),
            }
        });
    if let Err(e) = spawned {
        set_sign_in(id, SignIn::Failed(e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_id_is_the_servers() {
        let owner = *uuid::Uuid::parse_str("0b0c6a8e-3f2d-4b7e-9a51-2a1f3c4d5e6f")
            .unwrap()
            .as_bytes();
        let id = result_id(&owner, "beeptest.1765880000.csv");
        assert_eq!(
            uuid::Uuid::from_bytes(id).to_string(),
            "6fb0fdf2-b5fd-8a47-a487-4fa9be58ecdf"
        );
    }

    fn store() -> (tempfile::TempDir, Arc<Store>) {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::open(dir.path()).unwrap());
        (dir, store)
    }

    #[test]
    fn use_doesnt_wait_for_a_sync_thats_running() {
        let (_dir, store) = store();
        let a = add(&store, "", "127.0.0.1:9");
        let b = add(&store, "", "127.0.0.1:7");
        let used = || servers(&store).into_iter().find(|s| s.in_use).map(|s| s.id);
        {
            let _syncing = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
            use_server_soon(&store, b);
            assert_eq!((switching(), used()), (Some(b), Some(a)));
        }
        for _ in 0..500 {
            if switching().is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!((switching(), used()), (None, Some(b)));
    }

    const SIGNED_IN: &str = r#"{"server":"http://127.0.0.1:9","device_id":"d","device_key":"k",
        "user_id":"0b0c6a8e-3f2d-4b7e-9a51-2a1f3c4d5e6f","email":"chris@example.com",
        "synced_at":1765880000000}"#;

    #[test]
    fn a_file_from_before_the_list_is_its_first_server_in_use() {
        let (_dir, store) = store();
        std::fs::write(state_path(&store), SIGNED_IN).unwrap();
        let list = servers(&store);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].server, "http://127.0.0.1:9");
        assert_eq!(list[0].email.as_deref(), Some("chris@example.com"));
        assert!(list[0].in_use);
        assert_eq!(list[0].last.at, Some(1765880000000));
        assert_eq!(load(&store).unwrap().device_key, "k");
        // Written back as the list on the next change.
        edit(&store, list[0].id, "Home", "127.0.0.1:9");
        let raw: Value =
            serde_json::from_slice(&std::fs::read(state_path(&store)).unwrap()).unwrap();
        assert!(raw.get("device_key").is_none());
        assert_eq!(raw["servers"][0]["device_key"], "k");
        assert_eq!(servers(&store)[0].title(), "Home");

        // An address typed but never signed in to.
        std::fs::write(state_path(&store), r#"{"server":"http://10.0.0.2:2022"}"#).unwrap();
        let list = servers(&store);
        assert_eq!(list.len(), 1);
        assert!(list[0].in_use && list[0].email.is_none());
        assert!(load(&store).is_none());
        // Nothing at all.
        std::fs::write(state_path(&store), "{}").unwrap();
        assert!(servers(&store).is_empty());
    }

    #[test]
    fn servers_are_added_edited_used_and_deleted() {
        let (_dir, store) = store();
        assert!(servers(&store).is_empty());
        let home = add(&store, " Home ", "192.168.1.20:2022/");
        let club = add(&store, "", "127.0.0.1:9");
        let list = servers(&store);
        assert_eq!(list.len(), 2);
        // The first one saved is in use.
        assert!(list[0].in_use && !list[1].in_use);
        assert_eq!(list[0].title(), "Home");
        assert_eq!(list[0].server, "http://192.168.1.20:2022");
        assert_eq!(list[1].title(), "127.0.0.1:9");
        assert_eq!(list[1].server, "http://127.0.0.1:9");
        // A QR code's server is found by its address.
        assert_eq!(find_or_add(&store, "http://192.168.1.20:2022"), home);
        let third = find_or_add(&store, "http://10.0.0.3:2022");
        assert_eq!(servers(&store).len(), 3);

        // Signed in to the club: it's in use, and keeps its key.
        let a = Account {
            server: "http://127.0.0.1:9".into(),
            device_id: "d".into(),
            device_key: "k".into(),
            user_id: [7; 16],
            email: "chris@example.com".into(),
        };
        signed_in(&store, club, &a).unwrap();
        assert_eq!(load(&store), Some(a.clone()));
        // Using another keeps the club's sign-in for later.
        use_server(&store, home);
        assert!(load(&store).is_none());
        let list = servers(&store);
        assert!(list[0].in_use);
        assert_eq!(list[1].email.as_deref(), Some("chris@example.com"));
        use_server(&store, club);
        assert_eq!(load(&store), Some(a.clone()));

        // A new address for the club keeps its sign-in.
        edit(&store, club, "Club", "127.0.0.1:8");
        let now = load(&store).unwrap();
        assert_eq!(now.server, "http://127.0.0.1:8");
        assert_eq!(now.device_key, "k");

        // Deleting the one in use leaves none in use.
        delete(&store, club);
        assert!(load(&store).is_none());
        let list = servers(&store);
        assert_eq!(list.iter().map(|s| s.id).collect::<Vec<_>>(), [home, third]);
        assert!(list.iter().all(|s| !s.in_use));
        delete(&store, third);
        delete(&store, home);
        assert!(servers(&store).is_empty());
        // Ids aren't used again while one is saved; the next first is in use.
        let next = add(&store, "", "10.0.0.4:2022");
        assert!(servers(&store)[0].in_use);
        assert!(next >= 1);
    }

    #[test]
    fn addresses() {
        assert_eq!(
            normalize_server("192.168.2.10:2022/"),
            "http://192.168.2.10:2022"
        );
        assert_eq!(
            normalize_server("chris-computer:2022"),
            "http://chris-computer:2022"
        );
        assert_eq!(
            normalize_server("beep.example.com"),
            "https://beep.example.com"
        );
        assert_eq!(normalize_server("http://x.y"), "http://x.y");
        assert_eq!(host_of("ws://10.0.2.2:2022/v1/ws"), "10.0.2.2:2022");
    }

    #[test]
    fn qr_code_links() {
        let want = Some(("http://192.168.1.20:2022".into(), "ABCDEFGH".into()));
        // What the QR code holds, read by the app's scanner.
        assert_eq!(parse_link("http://192.168.1.20:2022/link/ABCDEFGH"), want);
        assert_eq!(
            parse_link(" http://192.168.1.20:2022/link/ABCDEFGH/ "),
            want
        );
        // What its page opens the app with, read by the phone's camera.
        assert_eq!(
            parse_link("beep://link?code=ABCDEFGH&server=http%3A%2F%2F192.168.1.20%3A2022"),
            want
        );
        assert_eq!(
            parse_link("https://beep.example.com/link/ABCD-EFGH"),
            Some(("https://beep.example.com".into(), "ABCD-EFGH".into()))
        );
        // Anything else.
        for other in [
            "https://shop.example.com/",
            "https://shop.example.com/link/",
            "https://shop.example.com/link/<script>",
            "beep://link?code=ABCDEFGH",
            "beep://link?code=ABCDEFGH&server=javascript%3Ax",
            "WIFI:S:home;T:WPA;P:secret;;",
            "%",
        ] {
            assert_eq!(parse_link(other), None, "{other}");
        }
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("a%zz"), "a%zz");
    }

    const ME: Id = [7; 16];
    const F: &str = "beepphone.1765880000.csv";
    const G: &str = "beepphone.1765880001.csv";
    const W: &str = "beeptest.1765880002.csv";

    fn entry_of(f: &str) -> Entry {
        Entry {
            f: f.into(),
            t: 1_765_880_000_000,
            m: 20,
            p: crate::tables::Prog::STANDARD,
            l: 7,
            s: 3,
            d: 1080,
            dur: 400,
            max: 0,
            avg: 0,
            late: None,
            tm: 0,
        }
    }

    #[test]
    fn a_token_says_the_maximum_heart_rate_when_theres_one() {
        let a = Account {
            server: "http://127.0.0.1:9".into(),
            device_id: "d".into(),
            device_key: "k".into(),
            user_id: ME,
            email: "runner@example.com".into(),
        };
        let keys = json!({"device_id": "d", "device_key": "k"});
        assert_eq!(token_request(&a, None), keys);
        assert_eq!(token_request(&a, Some(185))["max_heart_rate"], 185);
    }

    fn score(level: u32, shuttle: u32) -> Option<Score> {
        Some(Score { level, shuttle })
    }

    /// A store with the results `fs`, signed in to a server that doesn't
    /// answer: a sync does its steps before the hub, and fails there.
    fn signed_in_store(fs: &[&str]) -> (tempfile::TempDir, Arc<Store>) {
        let (dir, store) = store();
        for f in fs {
            store
                .add_synced(&entry_of(f), None, "", Some("log"))
                .unwrap();
        }
        let id = add(&store, "", "127.0.0.1:9");
        let a = Account {
            server: "http://127.0.0.1:9".into(),
            device_id: "d".into(),
            device_key: "k".into(),
            user_id: ME,
            email: "runner@example.com".into(),
        };
        signed_in(&store, id, &a).unwrap();
        assert!(sync(&store).is_err());
        (dir, store)
    }

    /// As a sync the hub's link was lost in leaves it.
    fn cut_short(store: &Store) {
        change_state(store, |s| {
            s.insert("dirty".into(), true.into());
        });
    }

    fn row(store: &Store, f: &str) -> Row {
        rows(&replica(store).unwrap()).unwrap()[f].clone()
    }

    #[test]
    fn changes_made_after_a_sync_cut_short_stay_and_go_up() {
        let (_dir, store) = signed_in_store(&[F, G, W]);
        store.set_note(F, "old").unwrap();
        assert!(sync(&store).is_err());
        cut_short(&store);
        store.set_note(F, "new").unwrap();
        store.edit(F, score(8, 1)).unwrap();
        store.delete(G).unwrap();
        store.delete(W).unwrap();
        // The hub had brought these down before the link was lost.
        let db = replica(&store).unwrap();
        db.execute(
            "UPDATE results SET note = $2 WHERE id = $1",
            (result_id(&ME, F), "from another phone"),
        )
        .unwrap();

        assert!(sync(&store).is_err());
        let r = store.result(F).unwrap();
        assert_eq!((r.note.as_str(), r.edit()), ("new", score(8, 1)));
        assert!(store.result(G).is_none() && store.result(W).is_none());
        assert_eq!(row(&store, F).note, "new");
        assert_eq!(row(&store, F).edit, score(8, 1));
        assert!(row(&store, G).deleted && row(&store, W).deleted);
        // A note taken off goes too.
        cut_short(&store);
        store.set_note(F, "").unwrap();
        store.edit(F, None).unwrap();
        assert!(sync(&store).is_err());
        assert_eq!(store.result(F).unwrap().note, "");
        assert_eq!(
            (row(&store, F).note, row(&store, F).edit),
            ("".into(), None)
        );
    }

    #[test]
    fn what_came_down_before_a_sync_was_cut_short_is_taken() {
        let (_dir, store) = signed_in_store(&[F]);
        store.set_note(F, "old").unwrap();
        assert!(sync(&store).is_err());
        let db = replica(&store).unwrap();
        db.execute(
            "UPDATE results SET note = $2, el = 8, es = 1 WHERE id = $1",
            (result_id(&ME, F), "from another phone"),
        )
        .unwrap();
        cut_short(&store);
        assert!(sync(&store).is_err());
        let r = store.result(F).unwrap();
        assert_eq!(
            (r.note.as_str(), r.edit()),
            ("from another phone", score(8, 1))
        );
        assert_eq!(row(&store, F).note, "from another phone");
    }

    #[test]
    fn results_that_dont_read_on_the_phone_arent_deleted_on_the_server() {
        let (dir, store) = signed_in_store(&[F, G, W]);
        store.set_note(F, "Windy").unwrap();
        store.delete(G).unwrap();
        assert!(sync(&store).is_err());
        std::fs::write(dir.path().join("results.json"), r#"{"results":[{"f":"#).unwrap();
        assert!(store.results().is_empty());
        assert!(sync(&store).is_err());
        assert!(!row(&store, F).deleted && row(&store, F).has_log);
        assert!(!row(&store, W).deleted && row(&store, W).has_log);
        // And they come back from it; the deleted one doesn't.
        pull(&store, &replica(&store).unwrap(), &ME).unwrap();
        assert_eq!(store.results().len(), 2);
        assert_eq!(store.result(F).unwrap().note, "Windy");
        assert!(store.result(G).is_none());
    }

    #[test]
    fn a_result_from_a_newer_app_is_left_alone() {
        let (_dir, store) = signed_in_store(&[F]);
        let db = replica(&store).unwrap();
        let mut newer = entry_of(G).json();
        newer["p"] = 99.into();
        db.execute(
            "INSERT INTO results (id, owner_id, f, t, entry, deleted)
             VALUES ($1, $2, $3, 1, $4, false)",
            (result_id(&ME, G), ME, G, newer.to_string()),
        )
        .unwrap();
        // One this app reads, with a field it doesn't know.
        let mut more = entry_of(F).json();
        more["later"] = true.into();
        db.execute(
            "UPDATE results SET entry = $2 WHERE id = $1",
            (result_id(&ME, F), more.to_string()),
        )
        .unwrap();
        cut_short(&store);
        assert!(sync(&store).is_err());
        assert!(sync(&store).is_err());
        assert_eq!(store.results().len(), 1);
        assert!(!row(&store, G).deleted);
        assert_eq!(row(&store, G).entry, newer.to_string());
        assert_eq!(row(&store, F).entry, more.to_string());
    }
}
