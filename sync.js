/* Beep Test's side of the sync with the Beep Test phone app, installed as
   module "beeptest.sync". The boot file hands it every GB() message from the
   phone whose t starts with "beeptest-", and lib.js and app.js ask it to
   tell the phone the watch's state when something the phone keeps changes:
   a test starting or ending, a result deleted, the course, speeds or GPS
   setting. While the phone shows its Test page it also hears how the test
   is going (the "live" event), and can start and stop one.

   Phone to watch: the Beep Test Android app broadcasts com.banglejs.uart.tx
   and Gadgetbridge passes the line on to the watch (or the phone writes it
   to the UART itself), where Android Integration calls GB(). Watch to phone:
   a Gadgetbridge intent message (needs "Allow Intents" in Gadgetbridge).
   The protocol is in docs/DEVELOPMENT.md, "The watch link". The phone app
   can also update Beep Test itself: that's console lines of their own, not
   GB() messages, which bring their own code and send the event "updated"
   (tools/install.js installJson, docs/DEVELOPMENT.md "Updating the watch
   app"). */
var S = require("Storage");
var HISTORY = "beeptest.json";
var SETTINGS = "beeptest.settings.json";
var STATE = "beeptest.state.json";
var SYNC = "beeptest.sync.json"; // {del: the logs of results deleted on the watch, newest last; police: 1 once a phone said it knows p 3; presets: the most presets a phone said it knows; table: 1 once a phone said it knows custom tables; alt: 1 once one said it knows alternating levels; iv: 1 once one said it knows intervals; edit: 1 once a phone said it edits scores}
var PACKAGE = "com.cbishopvelti.beep";
var ACTION = PACKAGE + ".WATCH";
var LOG = /^beeptest\.\d+\.csv$/;
var PIECE = 1000; // bytes of a file in each "log" message
var TICK = 50;    // ms between pieces, so the watch stays responsive
var SKIP = 10;    // pieces' worth of a log skipped per tick to reach the offset asked for
var KEEP = 30;    // deletions remembered, as many as results

var xfer; // the file being sent: {f, at, pos, file (a log's StorageFile) or data (the history), t (its timer)}

function connected() {
  return !!NRF.getSecurityStatus().connected;
}

/* Sends a Gadgetbridge intent message to the Beep Test Android app, as
   blink's watch app does. Extras go as strings, which is how Gadgetbridge
   puts them on the intent. Nothing is sent with no phone connected. */
function send(extra) {
  if (!connected()) return;
  var m = { t: "intent", target: "broadcastreceiver", action: ACTION, extra: extra };
  m["package"] = PACKAGE;
  var android;
  try { android = require("android"); } catch (e) { }
  if (android && android.gbSend) android.gbSend(m);
  else {
    Bluetooth.println("");
    Bluetooth.println(JSON.stringify(m));
  }
}

// E.CRC32 as an unsigned decimal, the same number as zlib's crc32
function crc(s) {
  return String(E.CRC32(s) >>> 0);
}

// The running test's log file name, or ""
function running() {
  return (S.readJSON(STATE, 1) || {}).file || "";
}

/* The history as JSON. Storage.writeJSON leaves the quotes off keys
   ({t:1781344800000,...}), which a JSON parser on the phone refuses, so
   the phone gets (and state's hist describes) JSON.stringify of it. */
function history() {
  var h = S.readJSON(HISTORY, 1);
  return h === undefined ? undefined : JSON.stringify(h);
}

/* The settings as the app reads them: m a course (default 20; 15 for the
   police test), p a progression (default 0, the standard speeds; a custom
   table as its string), gps, miss, mt and mw (Auto stop counts late
   beeps in the whole test, and warns only: true or false), tm (treadmill
   mode: lib.js tmSet), cd (the countdown, s: lib.js cdSet);
   and cm and cp, the last custom course and
   speeds set, which the app's menu offers again. */
function settings() {
  var s = S.readJSON(SETTINGS, 1) || {}, b = require("beeptest");
  s.p = b.prog(s.p) || 0;
  s.m = b.courseFor(s.m, s.p);
  s.miss = b.misses(s.miss);
  s.tm = b.tmSet(s.tm);
  s.cd = b.cdSet(s.cd);
  s.mt = s.mt === true;
  s.mw = s.mw === true;
  return s;
}

// A beeptest-set's sn: up to 20 digits (else undefined)
function tag(sn) {
  return typeof sn == "string" && sn.length <= 20 && /^\d+$/.test(sn) ? sn : undefined;
}

function synced() {
  var r = S.readJSON(SYNC, 1);
  return r && typeof r == "object" ? r : {};
}

/* How many presets (p 0 to this - 1) a phone has said it knows: the most
   a beeptest-sync's presets said, at least 4 once one said police 1 (the
   phone app that came with 0.0.8 says only that), else the first 3. */
function known(r) {
  return Math.max(r.presets || 0, r.police ? 4 : 3);
}

function tombstones() {
  var r = synced();
  return Array.isArray(r.del) ? r.del : [];
}

/* Tells the phone how the watch is: the version installed, the settings
   (as app.js reads them; p as text, "0" or "8.5+0.25"), the running test
   (or the one counting down), the history's length and CRC (so the phone
   fetches it only when it changed), what was deleted on the watch, n: the
   n of the beeptest-sync this answers (digits; "" when it answers none),
   so the phone can tell its answer from a state sent unasked, live "1":
   this watch app has the live link (beeptest-live and the rest), police
   "1": it has the UK police 15m test (p 3), and presets: how many presets
   it has (p 0 to presets - 1; "5" from 0.0.9, "6" from 0.0.24), and table "1": it takes a
   custom table, "t8.5x7;9x8" (from 0.0.10), and edit "1": it keeps a
   score edited on the phone (beeptest-edit, from 0.0.11), and shift "1":
   it takes beeptest-shift (from 0.0.14), and pause "1": it takes
   beeptest-pause and beeptest-resume (from 0.0.33), and miss: the auto stop
   setting (turn detection: beeps missed in a row that stop a test, "0"
   off, "1" to "5"; from 0.0.15), and tm: treadmill mode (lib.js tmSet:
   1 on, 2 the incline counts braking, 4 it adds air resistance, a fixed incline and the body weight, added
   up, as lib.js tmSet; from 0.0.16, and its presence says the app has it), and mt and mw: Auto stop counts late beeps in the
   whole test, and only warns ("1" or "0"; from 0.0.17, the same), and sn: the sn of the last
   beeptest-set taken that had one (digits; "" before the first; from 0.0.25, and its presence
   says the app has it), so the phone can tell which of its changes the settings here already
   include, and alt "1": it takes alternating levels, "a2x50:0" (from 0.0.27), and cd: the seconds
   a test counts down before it starts ("1" to "60"; from 0.0.29, and its presence says the app
   has the setting, and takes a beeptest-start with a cd over 10), and bat: the battery now, percent, and
   chg "1" while it's charging, else "0" (from 0.0.30), and altmax: the longest
   step back it takes, percent of its level ("200" from 0.0.32; 100 without it), and iv "1": it
   takes interval training, "i4x240x180" (from 0.0.37). A preset p is left out until
   a phone has said it knows it (beeptest-sync's presets, or police for p
   3), a table until one has said table 1, alternating levels until one
   has said alt 1, and intervals until one has said iv 1: a phone app from before it
   refuses a whole state with a p it doesn't know, and one without p reads
   as a watch with only the standard speeds. */
function state(n) {
  if (!connected()) return;
  var s = settings(), h = history(), b = require("beeptest"), r = synced(), q = b.base(s.p);
  var info = S.readJSON("beeptest.info", 1) || {};
  send({
    event: "state",
    v: String(info.version || ""),
    m: String(s.m),
    gps: s.gps ? "true" : "false",
    run: running(),
    hist: h === undefined ? "0:0" : h.length + ":" + crc(h),
    del: tombstones().join(","),
    n: typeof n == "string" && n.length <= 20 && /^\d+$/.test(n) ? n : "",
    p: (typeof q == "number" ? q >= known(r) : typeof q == "string" && !(b.interval(q) ? r.iv : r.table)) || q !== s.p && !r.alt ?
      undefined : b.progText(s.p),
    live: "1",
    police: "1",
    presets: String(b.PROGS.length),
    table: "1",
    alt: "1",
    altmax: String(b.ALTMAX),
    iv: "1",
    edit: "1",
    shift: "1",
    pause: "1",
    miss: String(s.miss),
    tm: String(s.tm),
    mt: s.mt ? "1" : "0",
    mw: s.mw ? "1" : "0",
    cd: String(s.cd),
    sn: tag(s.sn) || "",
    bat: String(E.getBattery()),
    chg: Bangle.isCharging() ? "1" : "0"
  });
}

function stop() {
  if (xfer && xfer.t) clearTimeout(xfer.t);
  xfer = undefined;
}

/* A load() (back to the clock, a message opening) ends a transfer without
   a word: it clears the timers and this module. So say it was cut off in
   KILLED, and the boot file sends state once the next app is up, which has
   the phone ask again from where it got to. */
var KILLED = "beeptest.xfer";
E.on("kill", function () {
  if (xfer) try { S.write(KILLED, xfer.f); } catch (e) { }
});

function end(len) {
  var f = xfer.f;
  stop();
  send({ event: "logend", f: f, len: String(len) });
}

// A file being sent is deleted: the phone hears it has no log
function gone(f) {
  if (xfer && xfer.f == f) end(-1);
}

/* Sends the next piece of the file being sent, one per tick. A log is a
   StorageFile, read from the start: up to SKIP pieces are passed over each
   tick until the offset asked for. The history is sent as it was when it
   was asked for (if it changes meanwhile, state says so, and the phone
   finds the CRC of what it got doesn't match and asks again). */
function next() {
  var x = xfer, s;
  x.t = undefined;
  if (!connected()) return stop();
  // a test started: reading storage must not delay its cues
  if (running()) {
    stop();
    return send({ event: "busy", f: x.f });
  }
  if (x.file) {
    for (var n = 0; x.pos < x.at && n < SKIP; n++) {
      s = x.file.read(Math.min(PIECE, x.at - x.pos));
      if (s === undefined) return end(x.pos);
      x.pos += s.length;
    }
    if (x.pos < x.at) {
      x.t = setTimeout(next, TICK);
      return;
    }
    s = x.file.read(PIECE);
    if (s === undefined) return end(x.pos);
  } else {
    if (x.pos >= x.data.length) return end(x.data.length);
    s = x.data.substr(x.pos, PIECE);
  }
  send({ event: "log", f: x.f, at: String(x.pos), crc: crc(s), d: s });
  x.pos += s.length;
  x.t = setTimeout(next, TICK);
}

/* beeptest-get: sends file f from byte `at`, replacing any transfer in
   progress. Only a log or the history, never while a test runs. */
function get(f, at) {
  stop();
  f = String(f);
  at = Math.floor(+at) || 0;
  if (at < 0) at = 0;
  if (running()) return send({ event: "busy", f: f });
  var x = { f: f, at: at, pos: 0 };
  if (LOG.test(f) && S.list(/^beeptest\.\d+\.csv\x01$/).indexOf(f + "\x01") >= 0) x.file = S.open(f, "r");
  else if (f == HISTORY && (x.data = history()) !== undefined) x.pos = at;
  else return send({ event: "logend", f: f, len: "-1" });
  xfer = x;
  x.t = setTimeout(next, 0);
}

/* beeptest-sync: deletes the results the phone deleted (their history
   entries and logs; never the running test's), then answers state,
   echoing the sync's n. police 1: the phone knows the police test;
   presets: how many presets it knows (a whole number); table 1: it knows
   custom tables; edit 1: it edits scores (beeptest-edit); alt 1: it knows
   alternating levels; iv 1: it knows intervals. Each kept for
   good, written only when it says more than before. (Nothing here depends
   on edit yet: a phone from before it ignores a history entry's el, es
   and ed, so the history carries them whatever the phone.) */
function sync(del, n, police, presets, table, ed, alt, iv) {
  var run = running(), r = synced(), w;
  if (police === 1 && !r.police) w = r.police = 1;
  if (typeof presets == "number" && presets == Math.floor(presets) && presets > (r.presets || 0) && presets < 100) w = r.presets = presets;
  if (table === 1 && !r.table) w = r.table = 1;
  if (ed === 1 && !r.edit) w = r.edit = 1;
  if (alt === 1 && !r.alt) w = r.alt = 1;
  if (iv === 1 && !r.iv) w = r.iv = 1;
  if (w) S.writeJSON(SYNC, r);
  var names = (Array.isArray(del) ? del : []).filter(function (f) {
    return typeof f == "string" && LOG.test(f) && f != run;
  });
  if (names.length) {
    var hist = S.readJSON(HISTORY, 1);
    if (Array.isArray(hist)) {
      var kept = hist.filter(function (r) { return !r || names.indexOf(r.f) < 0; });
      if (kept.length != hist.length) S.writeJSON(HISTORY, kept);
    }
    names.forEach(function (f) {
      gone(f);
      S.open(f, "r").erase();
    });
  }
  state(n);
}

function whole(x) {
  return typeof x == "number" && x == Math.floor(x);
}

/* beeptest-edit: the score the runner says they reached in result f (its
   log's name), from the phone, kept on its history entry beside the
   recorded l, s and d, which never change: el and es, the edited level
   and shuttle, and ed, the distance they give (the shuttles of the levels
   before, plus es, times the course). Without l and s, or with the
   recorded ones, the edit is taken off. A score that result's own test
   can't have is refused: 0.0, or a level from 1 to its last and from 1 to
   that level's shuttles (the scores lib.js result() gave before 0.0.19;
   the phone still sends a level run to its end as its last shuttle, not
   the next level's 0, so a watch from before takes it). So is a
   result the history hasn't got (the running test's isn't in it yet).
   Taken while a test runs, as a delete is. No answer: the beeptest-sync
   the phone sends after it answers state, with the new history's hist. */
function edit(e) {
  var f = e.f, l = e.l, s = e.s, hist = S.readJSON(HISTORY, 1), r, i, n, off;
  if (typeof f != "string" || !LOG.test(f) || !Array.isArray(hist)) return;
  for (i = 0; i < hist.length && !r; i++) if (hist[i] && hist[i].f == f) r = hist[i];
  if (!r || require("beeptest").interval(r.p)) return; // (intervals have no score to edit)
  off = l === undefined && s === undefined;
  if (!off) {
    // (counts: the running test's table stays the one kept, for its cues)
    n = require("beeptest").counts(r.m, r.p).n;
    if (!(whole(l) && whole(s) && (l == 0 && s == 0 || l >= 1 && l <= n.length && s >= 1 && s <= n[l - 1]))) return;
    off = l == r.l && s == r.s;
  }
  if (off) {
    if (r.el === undefined && r.es === undefined && r.ed === undefined) return;
    delete r.el;
    delete r.es;
    delete r.ed;
  } else {
    if (r.el === l && r.es === s) return;
    r.el = l;
    r.es = s;
    // (a level's end is the next one's 0: after the step back between them)
    i = s == n[l - 1] && l < n.length;
    r.ed = require("beeptest").ran(r.m, r.p, i ? l + 1 : l, i ? 0 : s);
  }
  S.writeJSON(HISTORY, hist);
  Bangle.emit("beeptest", { type: "edit", data: { f: f } });
}

/* The course (5 to 100 m), GPS speed, auto stop (miss, 0 to 5; mt and mw,
   true or false: late beeps counted in the whole test, warnings only),
   treadmill mode (tm, as lib.js tmSet), countdown (cd, 1 to 60 s; not a
   beeptest-start's, which is that test's alone) and speed progression (an index
   into the engine's PROGS: speeds, the police test, a custom [start, inc]
   or a custom table, "t8.5x7;9x8", or alternating levels on any of them,
   "a2x50:0", or intervals, "i4x240x180")
   chosen on the phone, saved and shown by the app if it's open (a
   "beeptest" event "settings"). Each one that isn't valid is left as it
   was. The police test is on 15m: with it the course is 15m, and another
   course on its own (as the app's Course) is the standard speeds. A custom
   course or speeds are kept as cm and cp too, and how levels alternate as
   al, for the app's menu, and intervals as iv, with the speeds they took
   the place of as bp. sn, the
   phone's name for this change (digits), is kept with them: state says
   the last one, so the phone knows this change is in what state says. */
function save(e) {
  var s = S.readJSON(SETTINGS, 1) || {}, b = require("beeptest");
  var m = b.course(e.m), p = b.prog(e.p);
  if (m) {
    s.m = m;
    if (m != 15 && m != 20 && !b.isPolice(p)) s.cm = m;
  }
  if (typeof e.gps == "boolean") s.gps = e.gps;
  if (e.miss !== undefined && b.misses(e.miss) === e.miss) s.miss = e.miss;
  if (e.tm !== undefined && e.tm !== true && b.tmSet(e.tm) === e.tm) s.tm = e.tm;
  if (e.t == "beeptest-set" && e.cd !== undefined && b.cdSet(e.cd) === e.cd) s.cd = e.cd;
  if (typeof e.mt == "boolean") s.mt = e.mt;
  if (typeof e.mw == "boolean") s.mw = e.mw;
  if (p !== undefined && b.interval(p)) {
    if (!b.interval(s.p)) s.bp = b.prog(s.p) || 0;
    s.p = s.iv = p;
  } else if (p !== undefined) {
    s.p = p;
    if (b.alt(p)) s.al = b.alt(p);
    p = b.base(p);
    if (typeof p != "number") s.cp = p;
  } else if (m && m != 15 && b.isPolice(s.p)) s.p = b.withAlt(0, b.alt(s.p));
  if (b.isPolice(s.p)) s.m = 15;
  if (tag(e.sn)) s.sn = e.sn;
  S.writeJSON(SETTINGS, s);
  Bangle.emit("beeptest", { type: "settings" });
}

// beeptest-set: save them and answer state
function set(e) {
  save(e);
  state();
}

/* The live link, while the phone shows its Test page: it says
   beeptest-live every 5 s, and the watch sends "live" now, on every change
   (a test armed, started, stopped, cancelled or ended) and every second
   while one counts down or runs, until 15 s after the last one, "on":false
   or a disconnect. Only in RAM: a load() ends it, and the phone's next
   beeptest-live starts it again. */
var live; // {at: getTime() the phone last said so, t: the timer, run: when a "run" one was last sent}

function liveOff() {
  if (!live) return;
  if (live.t) clearTimeout(live.t);
  live = undefined;
  Bangle.removeListener("beeptest", onTest);
  NRF.removeListener("disconnect", liveOff);
}

// Whether the phone still wants it
function fresh() {
  if (live && getTime() - live.at > 15) liveOff();
  return !!live;
}

/* The live event: the test counting down or running, or none ("idle"; with
   the test that just ended, f, and how: end "saved" or "cancelled"). sh:
   the answer to a beeptest-shift, on that one event ("<n>:<moved>").
   Running, with turn detection on: miss, the test's auto stop setting
   ("2"), late, the late beeps that count ("0"; "" while it can't tell
   the runner's turns yet): in a row, or with mt "1" in the whole test, and
   mw "1": warnings only. Without it, all "". ps: once it has been paused,
   "<n>:<at>", the last beeptest-pause's n and where it's paused, s since
   the start ("1:95.20"; "1:" when it has gone on), else ""; t runs on
   while it's paused. tm: on a treadmill (no
   turn detection then), its setting ("1", "7": tmSet's), else "". */
function liveEvent(end, f, sh) {
  // (t to the nearest hundredth, and never "-0.00": toFixed alone cuts)
  var i = require("beeptest").info();
  if (!i) return send({ event: "live", st: "idle", f: f || "", end: end || "", sh: sh });
  if (live) live.run = getTime();
  send({
    event: "live", st: "run", f: i.f, m: String(i.m), p: require("beeptest").progText(i.p),
    gps: i.gps ? "true" : "false", t: (Math.round(i.t * 100) / 100 || 0).toFixed(2), bpm: String(Math.round(i.bpm) || 0),
    gs: i.gps && !isNaN(i.gs) ? i.gs.toFixed(1) : "", sh: sh,
    miss: i.turn ? String(i.turn.of) : "", late: i.turn && i.turn.ok ? String(i.turn.x) : "",
    tm: i.tm ? String(i.tm) : "",
    ps: i.pn || i.pz !== undefined ? (i.pn || 0) + ":" + (i.pz !== undefined ? i.pz.toFixed(2) : "") : "",
    mt: i.turn && i.turn.mt ? "1" : "", mw: i.turn && i.turn.mw ? "1" : ""
  });
}

/* Every second while a test counts down or runs. One due just before a
   cue waits until just after it, so the cue isn't late. */
function tick(ms) {
  if (live.t) return;
  live.t = setTimeout(function () {
    live.t = undefined;
    if (!fresh()) return;
    var i = require("beeptest").info();
    if (!i) return; // nothing periodic with no test
    if (i.next > -0.05 && i.next < 0.06) return tick(Math.max(10, i.next * 1000 + 30));
    liveEvent();
    tick();
  }, ms || 1000);
}

// The engine's events (lib.js emit), while the link is live
function onTest(e) {
  if (!fresh()) return;
  if (e.type == "start" || e.type == "go") {
    // (at 0, the second's own may have just gone)
    if (!(e.type == "go" && getTime() - live.run < 0.1)) liveEvent();
    // the next a second after this one
    if (live.t) clearTimeout(live.t);
    live.t = undefined;
    tick();
  } else if (e.type == "miss" || e.type == "pause" || e.type == "unpause") liveEvent(); // a beep reached late: shown on the phone now
  else if (e.type == "done") liveEvent("saved", e.data.f);
  else if (e.type == "cancel") liveEvent("cancelled", e.data && e.data.f);
}

function liveOn() {
  if (!live) {
    live = {};
    Bangle.on("beeptest", onTest);
    NRF.on("disconnect", liveOff);
  }
  live.at = getTime();
}

// beeptest-live: on (answered with live now) or off
function liveMsg(on) {
  if (on === false) return liveOff();
  if (on !== true) return;
  liveOn();
  liveEvent();
  if (require("beeptest").active()) tick();
}

/* beeptest-start: save the settings it carries (as beeptest-set), then
   start a test with them cd seconds from now (0 to 60, before 0.0.29 to 10; default 3), unless
   one is counting down or running already. The engine's "start" sends live
   (the link is live from now) and state; with nothing started, they're
   sent here. The app is opened if it isn't on the screen, so the runner
   sees the countdown (the boot file picks the test up). */
function start(e) {
  var b = require("beeptest"), cd = e.cd;
  save(e);
  liveOn();
  if (b.active()) {
    liveEvent();
    tick();
    return state();
  }
  if (!(typeof cd == "number" && cd == Math.floor(cd) && cd >= 0 && cd <= b.MAX_CD)) cd = 3;
  var s = settings();
  b.start(s.m, { gps: !!s.gps, p: s.p, ms: s.miss, mt: s.mt, mw: s.mw, tm: s.tm, start: (getTime() + cd) * 1000 });
  if (global.__FILE__ != "beeptest.app.js") setTimeout(function () { load("beeptest.app.js"); }, 300);
}

/* beeptest-shift: move the start of the test counting down by d seconds
   (-2 to 2; less than 0 is sooner), so it starts when the phone's does:
   the phone works d out from how long its beeptest-start took to be
   answered. Answered at once with live, whose sh is "<n>:<d as moved>",
   n being this message's (a whole number, 0 to 999; else 0): "1:-0.08",
   or "1:0" when nothing was moved (no test, one already started or about
   to, a d out of range). The second's live goes on from this one. */
function shift(e) {
  var b = require("beeptest"), n = e.n, d = e.d;
  liveOn();
  if (!(typeof n == "number" && n == Math.floor(n) && n >= 0 && n <= 999)) n = 0;
  var moved = b.shift(d);
  liveEvent(undefined, undefined, n + ":" + (moved ? d.toFixed(2) : "0"));
  if (!b.active()) return;
  if (live.t) clearTimeout(live.t);
  live.t = undefined;
  tick();
}

/* beeptest-stop: stop and save the test (in its countdown, cancel it), or
   with cancel: true cancel it; the engine's "done" or "cancel" sends live
   (and state). With no test, live says so. */
function stopTest(e) {
  var b = require("beeptest");
  liveOn();
  if (!b.active()) return liveEvent();
  if (e.cancel === true) b.cancel();
  else b.stop(false);
}

/* beeptest-pause: pause number n of the test, as of at seconds since its
   start; beeptest-resume: that pause is over, the test's start moved d
   seconds later (0: not at all). "live" says what came of it (ps), now if
   nothing did: one heard before, or no test running. */
function pauseN(n) { return typeof n == "number" && n > 0 && n < 1e6 && n == Math.floor(n); }
function pauseTest(e) {
  liveOn();
  if (!pauseN(e.n) || !require("beeptest").pause(e.n, e.at)) liveEvent();
}
function resumeTest(e) {
  liveOn();
  if (!pauseN(e.n) || typeof e.d != "number" || !require("beeptest").unpause(e.n, e.d)) liveEvent();
}

/* A result deleted on the watch (its log file name): remembered in
   beeptest.sync.json, which state() reports, so the phone deletes it too.
   The caller deletes the files and sends state. */
function deleted(f) {
  var r = synced(), del = tombstones().filter(function (d) { return d != f; });
  del.push(f);
  while (del.length > KEEP) del.shift();
  r.del = del;
  S.writeJSON(SYNC, r);
  gone(f);
}

// A message from the phone ({t:"beeptest-..."}, from the boot file's GB())
function msg(e) {
  if (e.t == "beeptest-sync") sync(e.del, e.n, e.police, e.presets, e.table, e.edit, e.alt, e.iv);
  else if (e.t == "beeptest-get") get(e.f, e.at);
  else if (e.t == "beeptest-set") set(e);
  else if (e.t == "beeptest-live") liveMsg(e.on);
  else if (e.t == "beeptest-start") start(e);
  else if (e.t == "beeptest-stop") stopTest(e);
  else if (e.t == "beeptest-shift") shift(e);
  else if (e.t == "beeptest-pause") pauseTest(e);
  else if (e.t == "beeptest-resume") resumeTest(e);
  else if (e.t == "beeptest-edit") edit(e);
}

exports.state = state;
exports.msg = msg;
exports.deleted = deleted;
exports.crc = crc;
