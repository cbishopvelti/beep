//! Syncing results with a Beep server (`server/` in this repo), when the
//! phone is signed in to one (Technical settings' Server, `ui/server.rs`).
//!
//! The results stay plain files ([`crate::store`]); a bdb CRDT client
//! replica beside them (`server-db/`) holds the server's `results` table
//! (`server/priv/client_schema/001_results.sql`), and the hub on the
//! server's `/v1/ws` merges it with the server's, column by column, last
//! writer winning. A sync ([`sync`]) goes:
//!
//! 1. **Up.** What changed on the phone since the last sync goes into the
//!    replica: new results (with their logs once they're all here), edited
//!    scores, notes, deletes. The replica is what the phone and the server
//!    last agreed, so a row the phone no longer has was deleted here.
//! 2. **The hub.** A link that reconciles both ways and hangs up.
//! 3. **Down.** What came down goes into the store: results from another
//!    phone (or after a reinstall), edits, notes, logs the phone hasn't got,
//!    and deletes (from another phone or the website). A delete of a
//!    watch's result also deletes it on the watch, as one made here does.
//!
//! If the app stops between 2 and 3, the next sync does 3 first (`dirty`
//! in `server.json`), so nothing that came down reads as deleted here.
//!
//! Signing in takes a code from the server's Phones page, typed in or read
//! from its QR code ([`parse_link`]), (or the account's email and password) and keeps a device key in `server.json`; each sync
//! trades it for a 15-minute token ([`token`]). A refused key means the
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
static PENDING_LINK: Mutex<Option<String>> = Mutex::new(None);

/// Keeps what a QR code held for the UI, which signs in with it when it
/// next draws.
pub fn set_pending_link(url: &str) {
    *PENDING_LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(url.to_string());
    crate::platform::changed();
}

/// The QR code waiting to be used, taken (so it's used once):
/// `Some(None)` when it wasn't a Beep sign-in code.
pub fn take_link() -> Option<Option<(String, String)>> {
    let url = PENDING_LINK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()?;
    Some(parse_link(&url))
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
    body["app_version"] = json!(env!("CARGO_PKG_VERSION"));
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
/// this phone's key (unlinked on the website).
pub fn token(a: &Account) -> Outcome<Token> {
    let v = post(
        &a.server,
        "/api/devices/token",
        json!({"device_id": a.device_id, "device_key": a.device_key}),
    )?;
    Ok(Token {
        token: str_field(&v, "token")?,
        ws_url: str_field(&v, "ws_url")?,
    })
}

// --- server.json ---------------------------------------------------------

fn state_path(store: &Store) -> PathBuf {
    store.dir().join("server.json")
}

fn read_state(store: &Store) -> Map<String, Value> {
    std::fs::read(state_path(store))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn change_state(store: &Store, change: impl FnOnce(&mut Map<String, Value>)) {
    if let Err(e) = crate::store::update_json(&state_path(store), change) {
        log::error!("server: server.json: {e}");
    }
}

/// The account this phone is signed in to, if any.
pub fn load(store: &Store) -> Option<Account> {
    let s = read_state(store);
    let get = |k: &str| s.get(k).and_then(Value::as_str).map(str::to_string);
    let user_id = *uuid::Uuid::parse_str(&get("user_id")?).ok()?.as_bytes();
    Some(Account {
        server: get("server")?,
        device_id: get("device_id")?,
        device_key: get("device_key")?,
        user_id,
        email: get("email")?,
    })
}

/// The address last typed or signed in to, for the form.
pub fn last_server(store: &Store) -> String {
    read_state(store)
        .get("server")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// How the last sync went, for Technical settings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LastSync {
    /// When the last sync went through, ms since 1970.
    pub at: Option<i64>,
    /// Why the last one didn't, when it didn't.
    pub error: Option<String>,
    /// Why the phone isn't signed in any more (unlinked on the website).
    pub signed_out: Option<String>,
}

pub fn last_sync(store: &Store) -> LastSync {
    let s = read_state(store);
    LastSync {
        at: s.get("synced_at").and_then(Value::as_i64),
        error: s.get("error").and_then(Value::as_str).map(str::to_string),
        signed_out: s
            .get("signed_out")
            .and_then(Value::as_str)
            .map(str::to_string),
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

fn same_entry(row: &str, local: &Value) -> bool {
    serde_json::from_str::<Value>(row).is_ok_and(|v| v == *local)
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
                if !same_entry(&row.entry, &json) {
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
    // Rows the phone no longer has: deleted here since the last sync (or
    // not taken, with a tombstone).
    let here: std::collections::BTreeSet<&str> =
        results.iter().map(|r| r.entry.f.as_str()).collect();
    for (f, row) in &rows {
        if !row.deleted && !here.contains(f.as_str()) {
            db.execute(
                "UPDATE results SET deleted = true, log = NULL WHERE id = $1",
                (result_id(owner, f),),
            )?;
            n += 1;
        }
    }
    Ok(n)
}

/// Step 3: the server's changes into the store.
fn pull(store: &Store, db: &Db, owner: &Id) -> Result<usize, String> {
    let rows = rows(db).map_err(|e| e.to_string())?;
    let here: BTreeMap<String, TestResult> = store
        .results()
        .into_iter()
        .map(|r| (r.entry.f.clone(), r))
        .collect();
    let tombstones = store.tombstones();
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
                if row.edit != r.edit() && store.edit(f, row.edit).map_err(io)? {
                    n += 1;
                }
                if row.note != r.note && store.set_note(f, &row.note).map_err(io)? {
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
                let entry = serde_json::from_str::<Value>(&row.entry)
                    .ok()
                    .and_then(|v| Entry::from_value(&v))
                    .filter(|e| e.f == *f);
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
/// signed in. Its outcome is kept for Technical settings ([`last_sync`]).
pub fn sync(store: &Store) -> Result<Report, String> {
    let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(acct) = load(store) else {
        return Ok(Report::default());
    };
    let out = sync_as(store, &acct);
    match &out {
        Ok(report) => {
            log::info!("server: synced ({} up, {} down)", report.up, report.down);
            change_state(store, |s| {
                s.insert("synced_at".into(), crate::platform::now_ms().into());
                s.remove("error");
            });
            if report.down > 0 {
                crate::platform::changed();
            }
        }
        Err(e) => {
            log::info!("server: sync failed: {e}");
            change_state(store, |s| {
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
    let t = match token(acct) {
        Ok(t) => t,
        Err(Failure::Refused(why)) => {
            signed_out_by_server(store, &why);
            return Err(why);
        }
        Err(Failure::Network(e)) => return Err(e),
    };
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
/// the app opened, a pull to sync, a result came in or changed. Calls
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

/// Keeps a signed-in account: the replica starts empty for it (rows of an
/// account signed in before go, without deleting them anywhere).
pub fn signed_in(store: &Store, a: &Account) -> Result<(), String> {
    let _one = SYNCING.lock().unwrap_or_else(|e| e.into_inner());
    let db = replica(store).map_err(|e| e.to_string())?;
    forget_rows(&db).map_err(|e| e.to_string())?;
    let user = uuid::Uuid::from_bytes(a.user_id).to_string();
    change_state(store, |s| {
        s.clear();
        s.insert("server".into(), a.server.clone().into());
        s.insert("device_id".into(), a.device_id.clone().into());
        s.insert("device_key".into(), a.device_key.clone().into());
        s.insert("user_id".into(), user.into());
        s.insert("email".into(), a.email.clone().into());
    });
    Ok(())
}

/// Signs out: tells the server (if it can), and forgets the account and
/// the replica's rows. The phone's results stay.
pub fn sign_out(store: &Store) {
    if let Some(a) = load(store) {
        let _ = post(
            &a.server,
            "/api/devices/sign-out",
            json!({"device_id": a.device_id, "device_key": a.device_key}),
        );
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
    let server = last_server(store);
    change_state(store, |s| {
        s.clear();
        s.insert("server".into(), server.into());
        if let Some(why) = why {
            s.insert("signed_out".into(), why.into());
        }
    });
    crate::platform::changed();
}

/// Where a sign-in started from the form is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SignIn {
    #[default]
    Idle,
    Busy,
    Failed(String),
}

static SIGN_IN: Mutex<SignIn> = Mutex::new(SignIn::Idle);

pub fn sign_in_state() -> SignIn {
    SIGN_IN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_sign_in(s: SignIn) {
    *SIGN_IN.lock().unwrap_or_else(|e| e.into_inner()) = s;
    crate::platform::changed();
}

/// How the form signs in.
#[derive(Debug, Clone)]
pub enum Credentials {
    Code(String),
    Password { email: String, password: String },
}

/// Signs in on a thread of its own (the form's Sign in), then syncs.
pub fn start_sign_in(store: &Arc<Store>, server: &str, how: Credentials) {
    if sign_in_state() == SignIn::Busy {
        return;
    }
    set_sign_in(SignIn::Busy);
    let server = normalize_server(server);
    change_state(store, |s| {
        s.insert("server".into(), server.clone().into());
    });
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
                signed_in(&store, &a)?;
                Ok(a)
            }) {
                Ok(_) => {
                    set_sign_in(SignIn::Idle);
                    sync_soon(&store);
                }
                Err(e) => set_sign_in(SignIn::Failed(e)),
            }
        });
    if let Err(e) = spawned {
        set_sign_in(SignIn::Failed(e.to_string()));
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
}
