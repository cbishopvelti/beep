/* The files shared with the phone app's tests (android/), as blink's
   phone-line.txt: the Rust tests read the same files.

   tests/fixtures/watch-lines.txt is what the watch prints for the scripted
   exchange below, one message a line (each is printed after an empty line,
   left out here; Android Integration's own messages are left out too). The
   phone app's tests feed it to its sync engine and check what ends up
   stored. This test fails when the watch no longer prints exactly that;
   `BEEP_BLESS=1 node tests/run.js tests/fixtures.test.js` writes it again
   (then run the phone app's tests too). The version in its state lines is
   metadata.json's, so a new version needs that as well.

   tests/fixtures/phone-lines.txt is lines exactly as the phone app builds
   them, written by the phone app's tests: the watch must read each one,
   and answer it as docs/DEVELOPMENT.md says.

   Run: node tests/run.js tests/fixtures.test.js */
const fs = require("fs");
const path = require("path");
const { test, skip, assert } = require("./harness");
const { BT, PACKAGE, ours, untilEnd, makeLog, TABLES } = require("./helpers");

const WATCH_LINES = path.join(__dirname, "fixtures", "watch-lines.txt");
const PHONE_LINES = path.join(__dirname, "fixtures", "phone-lines.txt");
const A = "beeptest.1781344800.csv", B = "beeptest.1781258400.csv", C = "beeptest.1781172000.csv";
const D = "beeptest.1781085600.csv";
/* The n of the phone's sync in the exchange: the phone's tests
   (android/tests/fixtures.rs N) run the exchange's lines through its sync
   engine at a set time, and this is the n it gives the sync it sends in
   answer to the first state. */
const N = "1781400000050";
/* The n of the sync the phone sends after editing A's score, the edit
   part at the end (android/tests/fixtures.rs EDIT_N: the time it makes the
   edit at) */
const EDIT_N = "1781600000000";
/* The sn of the live part's three beeptest-set, as the phone app names them
   when it replays this exchange (android/tests/fixtures.rs SN: the times it
   makes those changes): the two before the tests started from the phone,
   and the table part's. */
const SN = ["1781400011000", "1781400016300", "1781400014000"];

/* The watch for both: three past tests, newest first (A, a 20 m test of
   400 s; B, 15 m, 150 s, on speed progression 1, as an engine with the
   Speeds setting writes it; C, 20 m, 30 s), and D deleted on the watch
   earlier. A and C are as an engine from before the Speeds setting writes
   them (no p), so the phone reads both. Nothing in it depends on the
   watch's clock. */
function setUp(h) {
  const hist = [makeLog(h, 1781344800, 20, 400), makeLog(h, 1781258400, 15, 150, 1), makeLog(h, 1781172000, 20, 30)];
  h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(hist)});require("beeptest.sync").deleted(${JSON.stringify(D)})`);
}

/* The watch's clock (getTime(), in s) when the live part of the exchange
   begins, so the tests it runs have the same start times and log names in
   every run (and with BEEP_TEST_TIME). */
const T0 = 1781517600;
/* The live part's test logs: the first is cancelled in its countdown (and
   erased), the second saved, then fetched as the phone would */
const L1 = "beeptest.1781517603.csv", L2 = "beeptest.1781517608.csv";
/* The police part's test, run to its end */
const L3 = "beeptest.1781517622.csv";
/* The table part's test, on TABLES.SHORT (10 m: 2 shuttles of 3 s, 1 of
   2.5 s, 2 of 2 s), run to its end with the Test page open */
const L4 = "beeptest.1781518443.csv";

/* The exchange: the phone connects (state, unasked); a sync deleting C,
   with the n the phone gives it (state, echoing it); the history fetched; A fetched whole; B from 0, then, after two
   pieces, from 2000 (as after the link dropped: the new get replaces the
   old); the course, GPS and speeds set (state).
   Then the live link, with the app open: an 18 m course and custom speeds
   set (state); the phone's Test page opens (live, idle); a test started
   from the phone 3 s ahead (live and state), a heart rate, its start
   moved 0.08 s sooner as the phone asks 0.15 s on (beeptest-shift: live,
   with sh), live every second through the countdown and the start,
   cancelled from the phone just under 2 s in (live idle "cancelled", state); the page's repeat
   (live, idle) 5 s after it opened; GPS turned on (state); another test
   started as the phone starts them (cd 3) and moved 0.1 s sooner 0.2 s
   on, with a GPS fix, the page's
   repeats every 5 s answered at once, stopped from the phone 9 s in (live idle "saved", state with
   the new history); its history and log fetched; the Test page closed (no
   answer).
   Then the UK police 15 m test: chosen in the phone's Settings (state: 15
   m, p "3"), started from the phone (live and state), the Test page
   closed, run on the watch to its end after level 13 (state, with the new
   history), its history and log fetched.
   Then a custom table (TABLES.SHORT, three levels on 10 m): set from the
   phone (state: 10 m, p the table), the Test page opened (live, idle),
   started from the phone (live and state), a heart rate, live every
   second (the page's repeats every 4 s) to its end after level 3, 12.5 s
   in (live idle "saved", state with the new history), its history and log
   fetched, the Test page closed.
   Last, A's score edited on the phone (it recorded 7.3: 5.2), the sync
   the phone sends after the edit (state, echoing its n, with the new
   history's hist) and the history fetched, with the edit on A's entry
   (el, es and ed beside l, s and d). Only lines the phone sends
   (android/src/link.rs), so the phone's tests (android/tests/fixtures.rs)
   can replay it as it would come. */
async function exchange(h) {
  setUp(h);
  await h.connect();
  await h.wait(3500);
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1, edit: 1, del: [C], n: N });
  let from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: A, at: 0 });
  await untilEnd(h, A, from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: B, at: 0 });
  while (ours(h).slice(from).length < 2) await h.wait(10);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: B, at: 2000 });
  await untilEnd(h, B, from);
  await h.gb({ t: "beeptest-set", m: 15, gps: true, p: 1 });

  h.lines(); // (a load() starts the watch's record of them again)
  await h.load("beeptest.app.js");
  h.tx(`global.OFF=${T0}-getTime();(function(g){global.getTime=function(){return g()+OFF}})(getTime)`);
  const start = { t: "beeptest-start", m: 18, p: [8.5, 0.25], gps: false, cd: 3 };
  await h.gb({ t: "beeptest-set", m: 18, gps: false, p: [8.5, 0.25], sn: SN[0] });
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb(start);
  h.tx('Bangle.emit("HRM",{bpm:150,confidence:90})');
  // the phone's move, 0.15 s after its start: 0.08 s sooner
  await h.wait(100);
  await h.gb({ t: "beeptest-shift", d: -0.08, n: 1 });
  await h.wait(4700);
  await h.gb({ t: "beeptest-stop", cancel: true });
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-set", gps: true, sn: SN[1] });
  start.gps = true;
  await h.gb(start);
  h.tx('Bangle.emit("HRM",{bpm:162,confidence:90});Bangle.emit("GPS",{fix:1,speed:11.34,lat:51.5,lon:-0.12})');
  // its move again, 0.2 s after the start: 0.1 s sooner
  await h.wait(150);
  await h.gb({ t: "beeptest-shift", d: -0.1, n: 1 });
  await h.wait(4600);
  await h.gb({ t: "beeptest-live", on: true });
  h.tx('Bangle.emit("HRM",{bpm:171,confidence:90})');
  await h.wait(4950);
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(1900);
  await h.gb({ t: "beeptest-stop" });
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: L2, at: 0 });
  await untilEnd(h, L2, from);
  await h.gb({ t: "beeptest-live", on: false });
  await h.wait(2100);

  await h.gb({ t: "beeptest-set", m: 15, gps: false, p: 3 });
  await h.gb({ t: "beeptest-start", m: 15, p: 3, gps: false, cd: 3 });
  await h.gb({ t: "beeptest-live", on: false });
  for (let i = 0; i < 90 && h.eval(`${BT}.active()`); i++) await h.wait(10000);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: L3, at: 0 });
  await untilEnd(h, L3, from);

  await h.gb({ t: "beeptest-set", m: 10, gps: false, p: TABLES.SHORT, sn: SN[2] });
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-start", m: 10, p: TABLES.SHORT, gps: false, cd: 3 });
  h.tx('Bangle.emit("HRM",{bpm:165,confidence:90})');
  for (let i = 0; i < 4; i++) {
    await h.wait(4000);
    await h.gb({ t: "beeptest-live", on: true });
  }
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: L4, at: 0 });
  await untilEnd(h, L4, from);
  await h.gb({ t: "beeptest-live", on: false });

  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1, edit: 1, n: EDIT_N });
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  return h.lines().filter(l => JSON.parse(l).package == PACKAGE);
}

test("tests/fixtures/watch-lines.txt is what the watch prints for the scripted exchange", async h => {
  const lines = await exchange(h);
  let ev = lines.map(l => JSON.parse(l).extra);
  // what the exchange is meant to show, so a change to it is noticed
  // (the police test's part, after the last line the Test page sent)
  const police = ev.findIndex(e => e.event == "state" && e.p == "3");
  assert(police > 0, "the police test's part");
  const table = ev.findIndex(e => e.event == "state" && /^t/.test(e.p));
  assert(table > police, "the custom table's part, after it");
  const edit = ev.findIndex(e => e.event == "state" && e.n == EDIT_N);
  assert(edit > table, "the edit's part, after that");
  assert(ev.filter(e => e.event == "state").every(e => e.edit == "1"), "every state: a watch that keeps edits");
  const all = ev.slice(0, table), tab = ev.slice(table, edit), ed = ev.slice(edit);
  ev = ev.slice(0, police);
  const states = ev.filter(e => e.event == "state");
  assert.eq(states.length, 9, "nine states");
  assert.eq(ev[1].del, D, "the deletion on the watch");
  assert(!ev[1].hist.startsWith("0:"), "a history");
  assert.eq(ev.filter(e => e.event == "logend").map(e => e.f), ["beeptest.json", A, B, "beeptest.json", L2]);
  assert.eq(ev.filter(e => e.f == B && e.event == "log").map(e => e.at).slice(0, 3), ["0", "1000", "2000"]);
  assert.eq(states.map(e => [e.m, e.gps, e.p]), [["20", "false", "0"], ["20", "false", "0"], ["15", "true", "1"],
    ["18", "false", "8.5+0.25"], ["18", "false", "8.5+0.25"], ["18", "false", "8.5+0.25"], ["18", "true", "8.5+0.25"],
    ["18", "true", "8.5+0.25"], ["18", "true", "8.5+0.25"]], "the course and speeds, and the ones set");
  assert.eq(states.map(e => e.run), ["", "", "", "", L1, "", "", L2, ""], "the tests running");
  assert(states.every(e => e.live == "1" && e.police == "1" && e.presets == "6" && e.table == "1"),
    "a watch with the live link, the police test, 6 presets and custom tables");
  assert.eq(states.map(e => e.n), ["", N, "", "", "", "", "", "", ""], "only the sync's answer echoes its n");
  // the live events: idle when the Test page opens; the first test from its
  // countdown (t from -3) until it's cancelled; idle again (the page's
  // repeat); the second from its start until it's stopped and saved
  const live = ev.filter(e => e.event == "live");
  assert.eq(live.filter(e => e.st == "idle"), [{ event: "live", st: "idle", f: "", end: "" },
    { event: "live", st: "idle", f: L1, end: "cancelled" }, { event: "live", st: "idle", f: "", end: "" },
    { event: "live", st: "idle", f: L2, end: "saved" }]);
  const run = f => live.filter(e => e.st == "run" && e.f == f);
  assert.eq(run(L1)[0], { event: "live", st: "run", f: L1, m: "18", p: "8.5+0.25", gps: "false", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  // the answers to the phone's moves: the start that much sooner
  assert.eq(live.filter(e => e.sh).map(e => [e.f, e.t, e.sh]), [[L1, "-2.77", "1:-0.08"], [L2, "-2.70", "1:-0.10"]]);
  assert(states.every(e => e.shift == "1"), "a watch that takes beeptest-shift");
  assert(run(L1).length >= 5 && run(L2).length >= 12, "every second: " + run(L1).length + ", " + run(L2).length);
  assert.eq(run(L2)[0], { event: "live", st: "run", f: L2, m: "18", p: "8.5+0.25", gps: "true", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert.eq(run(L2).slice(1).map(e => e.gs).filter(g => g != "11.3"), [], "GPS speed, 1 decimal, once there's a fix");
  for (const r of live.filter(e => e.st == "run")) assert(/^-?\d+\.\d\d$/.test(r.t), "t with 2 decimals: " + r.t);
  for (const r of [run(L1), run(L2)])
    for (let i = 1; i < r.length; i++) assert(r[i].t - r[i - 1].t <= 1.05, "a second apart: " + r.map(e => e.t));
  assert.eq(run(L2).slice(-1)[0].bpm, "171", "the heart rate");
  const hist = JSON.parse(ev.filter(e => e.f == "beeptest.json" && e.event == "log").slice(-1)[0].d);
  assert.eq([hist.length, hist[0].f, hist[0].m, hist[0].p, hist[0].l, hist[0].s], [3, L2, 18, [8.5, 0.25], 1, 1], "the saved test");
  // the police test: set (state), started (live and state), then nothing
  // until it ends (state with the new history), its history and log
  const pol = all.slice(police);
  assert.eq(pol.filter(e => e.event == "state").map(e => [e.m, e.gps, e.p, e.run, e.police]),
    [["15", "false", "3", "", "1"], ["15", "false", "3", L3, "1"], ["15", "false", "3", "", "1"]]);
  assert.eq(pol.filter(e => e.event == "live"), [{ event: "live", st: "run", f: L3, m: "15", p: "3", gps: "false", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" }]);
  assert.eq(pol.filter(e => e.event == "logend").map(e => e.f), ["beeptest.json", L3]);
  const phist = JSON.parse(pol.filter(e => e.f == "beeptest.json" && e.event == "log").map(e => e.d).join(""));
  assert.eq([phist.length, phist[0].f, phist[0].m, phist[0].p, phist[0].l, phist[0].s, phist[0].d], [4, L3, 15, 3, 17, 14, 2670], "the police test, to its end");
  const plog = pol.filter(e => e.f == L3 && e.event == "log").map(e => e.d).join("");
  assert.eq(plog.split("\n")[0].split(",").slice(3), ["15", "3"], "its log's start line");
  assert(/\nend,813\.2,17,14,2670,/.test(plog), "its end line");
  // the custom table: set (state), the page open (live idle), started
  // (live and state), live every second to its end (live idle saved,
  // state with the new history), its history and log
  assert.eq(tab.filter(e => e.event == "state").map(e => [e.m, e.gps, e.p, e.run, e.table]),
    [["10", "false", TABLES.SHORT, "", "1"], ["10", "false", TABLES.SHORT, L4, "1"], ["10", "false", TABLES.SHORT, "", "1"]]);
  const tlive = tab.filter(e => e.event == "live");
  assert.eq(tlive.filter(e => e.st == "idle"), [{ event: "live", st: "idle", f: "", end: "" },
    { event: "live", st: "idle", f: L4, end: "saved" }, { event: "live", st: "idle", f: "", end: "" }]);
  const trun = tlive.filter(e => e.st == "run");
  assert.eq(trun[0], { event: "live", st: "run", f: L4, m: "10", p: TABLES.SHORT, gps: "false", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert(trun.length >= 16 && trun.every(e => e.f == L4 && e.p == TABLES.SHORT && e.m == "10"), "every second: " + trun.length);
  assert(+trun[trun.length - 1].t > 11.9 && +trun[trun.length - 1].t < 12.5, "the last before its end: " + trun[trun.length - 1].t);
  assert.eq(tab.filter(e => e.event == "logend").map(e => e.f), ["beeptest.json", L4]);
  const thist = JSON.parse(tab.filter(e => e.f == "beeptest.json" && e.event == "log").map(e => e.d).join(""));
  assert.eq([thist.length, thist[0].f, thist[0].m, thist[0].p, thist[0].l, thist[0].s, thist[0].d, thist[0].max],
    [5, L4, 10, TABLES.SHORT, 3, 2, 50, 165], "the table's test, to its end");
  const tlog = tab.filter(e => e.f == L4 && e.event == "log").map(e => e.d).join("");
  assert.eq(tlog.split("\n")[0].split(",").slice(3), ["10", TABLES.SHORT], "its log's start line");
  assert(/\nend,12\.5,3,2,50,165,165\n$/.test(tlog), "its end line: " + tlog.slice(-40));
  // the edit: the sync's answer (with the new history's hist), and the
  // history with el, es and ed on A's entry, its l, s and d as recorded
  assert.eq(ed.map(e => e.event), ["state", "log", "logend"], "the answer, then the history");
  const ehist = JSON.parse(ed[1].d);
  assert.eq(ed[0].hist, ed[1].d.length + ":" + require("zlib").crc32(Buffer.from(ed[1].d, "latin1")), "its hist");
  assert.eq(ehist.map(e => e.f), [L4, L3, L2, A, B]);
  assert.eq(ehist[3], { t: 1781344800000, m: 20, l: 7, s: 3, d: 1080, dur: 400, max: 139, avg: 120, f: A, el: 5, es: 2, ed: 680 }, "A, edited");
  assert(ehist.every((e, i) => i == 3 || !("el" in e || "es" in e || "ed" in e)), "the others as they were");
  assert(lines.every(l => /^[\x20-\x7e]*$/.test(l)), "ASCII, one message a line");

  const text = lines.join("\n") + "\n";
  if (process.env.BEEP_BLESS) {
    fs.mkdirSync(path.dirname(WATCH_LINES), { recursive: true });
    fs.writeFileSync(WATCH_LINES, text);
    console.log(`       wrote ${path.relative(process.cwd(), WATCH_LINES)} (${lines.length} lines)`);
    return;
  }
  const want = fs.existsSync(WATCH_LINES) ? fs.readFileSync(WATCH_LINES, "latin1") : "";
  if (text != want) {
    const old = want.split("\n");
    const i = lines.findIndex((l, n) => l != old[n]);
    throw new Error(`tests/fixtures/watch-lines.txt is out of date (line ${i + 1} differs: ` +
      `now ${JSON.stringify((lines[i] || "").slice(0, 120))}, file has ${JSON.stringify((old[i] || "").slice(0, 120))}). ` +
      "If the change is meant, run BEEP_BLESS=1 node tests/run.js tests/fixtures.test.js, then the phone app's tests (they read it).");
  }
});

test("tests/fixtures/phone-lines.txt: the watch reads every line the phone app builds", async h => {
  if (!fs.existsSync(PHONE_LINES)) skip("no tests/fixtures/phone-lines.txt yet (the phone app's tests write it)");
  const lines = fs.readFileSync(PHONE_LINES, "latin1").split("\n").filter(l => l);
  assert(lines.length > 0, "some lines");
  setUp(h);
  await h.connect();
  await h.wait(3500);
  h.log.length = 0;
  /* What each answers: a get, its pieces (or busy); beeptest-live, live
     (and with "on":false nothing); beeptest-start, live and state; beeptest-stop,
     live (and state when it stopped a test); the others, state */
  const answers = {
    "beeptest-get": ["log", "logend", "busy"], "beeptest-live": ["live"], "beeptest-start": ["live", "state"],
    "beeptest-stop": ["live", "state"], "beeptest-shift": ["live"],
    "beeptest-pause": ["live"], "beeptest-resume": ["live"]
  };
  // A's entry in the history (beeptest-edit answers nothing: the sync after it does)
  const entryOf = f => (h.eval('require("Storage").readJSON("beeptest.json",1)') || []).find(e => e.f == f);
  const recorded = entryOf("beeptest.1781344800.csv");
  const seen = {};
  // p's text form, as state and live carry it: "1", "8.5+0.25"
  const text = p => Array.isArray(p) ? p[0] + "+" + p[1] : String(p);
  let started; // the test the last beeptest-start began, as its first live said
  let named = ""; // the sn of the last beeptest-set that had one
  for (const line of lines) {
    assert(/^\x10GB\(.*\)$/.test(line), "a GB() line: " + JSON.stringify(line));
    assert(/^[\x20-\x7e]*$/.test(line.slice(1)), "ASCII only, as Gadgetbridge sends ISO-8859-1: " + JSON.stringify(line));
    const m = JSON.parse(line.slice(4, -1));
    assert(/^beeptest-/.test(m.t), "a Beep Test message: " + m.t);
    seen[m.t] = 1;
    // A Stop & save after the start (one in the countdown is a cancel)
    // (and a pause once it has started)
    if (m.t == "beeptest-stop" && !m.cancel || m.t == "beeptest-pause")
      for (let i = 0; i < 100 && !(h.eval(`(${BT}.status()||{t:-1}).t`) >= 0.5); i++) await h.wait(100);
    const from = ours(h).length;
    h.emu.tx(line + "\n");
    await h.wait(50);
    if (m.t == "beeptest-get") await untilEnd(h, String(m.f), from);
    const sent = ours(h).slice(from), got = sent.map(e => e.event);
    const want = answers[m.t] || ["state"];
    if (m.t == "beeptest-live" && m.on === false) assert.eq(got, [], "nothing for the Test page closing");
    else if (m.t == "beeptest-edit") {
      assert.eq(got, [], "nothing for an edit");
      const e = entryOf(m.f);
      assert.eq([e.l, e.s, e.d], [recorded.l, recorded.s, recorded.d], "the recorded score as it was: " + line);
      if (m.l === undefined) assert(!("el" in e || "es" in e || "ed" in e), "the edit taken off: " + JSON.stringify(e));
      else assert.eq([e.el, e.es, e.ed > 0], [m.l, m.s, true], "the edit kept: " + JSON.stringify(e));
    } else {
      assert(got.length && got.every(e => want.includes(e)), `${m.t} answered with ${want}: ${got}`);
      if (want[0] == "live") assert(got.includes("live"), `${m.t} answered with live: ${got}`);
    }
    const state = sent.filter(e => e.event == "state").pop(), live = sent.filter(e => e.event == "live");
    if (m.t == "beeptest-set" || m.t == "beeptest-start") {
      // the settings it carries, taken (state says them back)
      if (m.m !== undefined) assert.eq(state.m, String(m.m), "the course: " + line);
      if (m.gps !== undefined) assert.eq(state.gps, String(m.gps), "GPS: " + line);
      if (m.p !== undefined) assert.eq(state.p, text(m.p), "the speeds: " + line);
      if (m.miss !== undefined) assert.eq(state.miss, String(m.miss), "Auto stop: " + line);
      if (m.t == "beeptest-set" && m.cd !== undefined) assert.eq(state.cd, String(m.cd), "Countdown: " + line);
      if (m.tm !== undefined) assert.eq(state.tm, String(m.tm), "Treadmill: " + line);
      // the phone's name for the change, said back from then on
      if (m.sn !== undefined) named = m.sn;
      assert.eq(state.sn, named, "the last sn taken: " + line);
      assert.eq(state.live, "1", "a watch with the live link");
    }
    if (m.t == "beeptest-live" && m.on === true) assert.eq(live, [{ event: "live", st: "idle", f: "", end: "" }], "no test yet");
    if (m.t == "beeptest-start") {
      assert(got.includes("state"), "and state: " + got);
      // its countdown, from cd seconds before the start, with the line's settings
      assert.eq(live.length, 1, "one live: " + JSON.stringify(live));
      started = live[0].f;
      assert(/^beeptest\.\d+\.csv$/.test(started), "the test's log: " + started);
      assert.eq(live[0], { event: "live", st: "run", f: started, m: String(m.m), p: text(m.p), gps: String(m.gps),
        t: (-m.cd).toFixed(2), bpm: "0", gs: "", miss: state.miss, late: "", tm: +state.tm & 1 ? state.tm : "", ps: "",
        mt: state.miss != "0" && !(+state.tm & 1) && state.mt == "1" ? "1" : "", mw: state.miss != "0" && !(+state.tm & 1) && state.mw == "1" ? "1" : "" }, "the test started: " + line);
      assert.eq(state.run, started, "state says it's running");
      // the app opens, to show the countdown
      for (let i = 0; i < 50 && h.eval("global.__FILE__") != "beeptest.app.js"; i++) await h.wait(50);
      assert.eq(h.eval("global.__FILE__"), "beeptest.app.js", "the app opened");
      await h.wait(200);
    }
    if (m.t == "beeptest-shift") {
      // the countdown's start moved, and live says so (t by the moved start)
      assert.eq(live.length, 1, "one live: " + JSON.stringify(live));
      assert.eq([live[0].st, live[0].f, live[0].sh], ["run", started, m.n + ":" + m.d.toFixed(2)], "the start moved: " + line);
      assert(+live[0].t < 0, "in its countdown: " + live[0].t);
    }
    if (m.t == "beeptest-pause" || m.t == "beeptest-resume") {
      const paused = m.t == "beeptest-pause";
      assert.eq([live.length, live[0].f, live[0].ps], [1, started, m.n + ":" + (paused ? m.at.toFixed(2) : "")], "paused, or gone on: " + line);
      assert.eq(h.eval(`${BT}.status().paused`), paused, "and the test is: " + line);
    }
    if (m.t == "beeptest-stop") {
      // stopped and saved, or cancelled (no result)
      assert.eq(live, [{ event: "live", st: "idle", f: started, end: m.cancel ? "cancelled" : "saved" }], "the test ended: " + line);
      assert.eq(state && state.run, "", "and state says none runs");
      const saved = h.eval('(require("Storage").readJSON("beeptest.json",1)||[]).map(function(e){return e.f})');
      assert.eq(saved.includes(started), !m.cancel, "a result only when saved");
    }
    if (m.t == "beeptest-sync" || m.t == "beeptest-set") assert.eq(sent[0].n, m.n || "", `${m.t}'s state echoes its n`);
  }
  for (const t of ["beeptest-sync", "beeptest-get", "beeptest-set", "beeptest-live", "beeptest-start", "beeptest-stop", "beeptest-edit",
    "beeptest-shift", "beeptest-pause", "beeptest-resume"])
    assert(seen[t], "a " + t + " line");
  // and every kind of the new ones the phone sends
  const has = f => lines.some(l => f(JSON.parse(l.slice(4, -1))));
  assert(has(m => m.t == "beeptest-live" && m.on === true) && has(m => m.t == "beeptest-live" && m.on === false), "live on and off");
  assert(has(m => m.t == "beeptest-start" && m.p === 0) && has(m => m.t == "beeptest-start" && Array.isArray(m.p) && m.m != 20 && m.m != 15),
    "a start with the standard speeds, and one with custom speeds on another course");
  assert(has(m => m.t == "beeptest-stop" && !m.cancel) && has(m => m.t == "beeptest-stop" && m.cancel === true), "stop and cancel");
  assert(has(m => m.t == "beeptest-set" && m.tm & 1) && has(m => m.t == "beeptest-set" && m.tm === 6), "Treadmill on and off");
  assert(has(m => m.t == "beeptest-set" && Array.isArray(m.p) && m.m != 20 && m.m != 15), "a set with a custom course and speeds");
  assert(has(m => m.t == "beeptest-set" && m.p === 3 && m.m === 15) && has(m => m.t == "beeptest-start" && m.p === 3 && m.m === 15),
    "a set and a start with the police test, on 15 m");
  assert(has(m => m.t == "beeptest-set" && m.p === 4) && has(m => m.t == "beeptest-start" && m.p === 4),
    "a set and a start with 8.5, 9.0, 9.5... (p 4)");
  assert(has(m => m.t == "beeptest-set" && m.p === 5), "a set with the police test on its printed times (p 5)");
  assert(has(m => m.t == "beeptest-sync" && m.police === 1 && m.presets === 6), "a sync saying the presets the phone knows");
  assert(lines.filter(l => /"t":"beeptest-sync"/.test(l)).every(l => JSON.parse(l.slice(4, -1)).table === 1),
    "every sync saying the phone knows custom tables");
  assert(lines.filter(l => /"t":"beeptest-sync"/.test(l)).every(l => JSON.parse(l.slice(4, -1)).edit === 1),
    "and edits scores");
  assert(has(m => m.t == "beeptest-edit" && m.l !== undefined) && has(m => m.t == "beeptest-edit" && m.l === undefined && m.s === undefined),
    "an edit and its removal");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json",1).edit'), 1, "the watch keeps that it does");
  assert(has(m => m.t == "beeptest-set" && m.p === "i4x240x180x600"), "a set with interval training");
  assert(has(m => m.t == "beeptest-set" && /^t/.test(m.p)) && has(m => m.t == "beeptest-start" && typeof m.p == "string"),
    "a set and a start with a custom table");
  assert(lines.filter(l => /"p":"/.test(l)).every(l => /^\x10GB\(.*"p":"(t[0-9.x;]+|i[0-9]+x[0-9]+x[0-9]+(x[0-9]+)?)"[,}]/.test(l)), "tables in their one form");
  assert(!h.eval(`require("beeptest").active()`), "the tests it started stopped");
  assert(!h.log.some(l => /GB Unknown/.test(l)), "none reached Android Integration");
  assert.eq(h.errors, []);
});
