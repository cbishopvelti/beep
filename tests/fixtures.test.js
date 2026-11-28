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
const { PACKAGE, ours, untilEnd, makeLog } = require("./helpers");

const WATCH_LINES = path.join(__dirname, "fixtures", "watch-lines.txt");
const PHONE_LINES = path.join(__dirname, "fixtures", "phone-lines.txt");
const A = "beeptest.1781344800.csv", B = "beeptest.1781258400.csv", C = "beeptest.1781172000.csv";
const D = "beeptest.1781085600.csv";
/* The n of the phone's sync in the exchange: the phone's tests
   (android/tests/fixtures.rs N) run the exchange's lines through its sync
   engine at a set time, and this is the n it gives the sync it sends in
   answer to the first state. */
const N = "1781400000050";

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
const L1 = "beeptest.1781517603.csv", L2 = "beeptest.1781517605.csv";

/* The exchange: the phone connects (state, unasked); a sync deleting C,
   with the n the phone gives it (state, echoing it); the history fetched; A fetched whole; B from 0, then, after two
   pieces, from 2000 (as after the link dropped: the new get replaces the
   old); the course, GPS and speeds set (state).
   Then the live link, with the app open: an 18 m course and custom speeds
   set (state); the phone's Test page opens (live, idle); a test started
   from the phone 3 s ahead (live and state), a heart rate, live every
   second through the countdown and the start, cancelled from the phone 2 s
   in (live idle "cancelled", state); another started at once (cd 0), run
   for 9 s and stopped from the phone (live idle "saved", state with the
   new history); its history and log fetched; the Test page closed (no
   answer). */
async function exchange(h) {
  setUp(h);
  await h.connect();
  await h.wait(3500);
  await h.gb({ t: "beeptest-sync", del: [C], n: N });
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
  await h.gb({ t: "beeptest-set", m: 18, gps: false, p: [8.5, 0.25] });
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb(start);
  h.tx('Bangle.emit("HRM",{bpm:150,confidence:90})');
  await h.wait(4950);
  await h.gb({ t: "beeptest-stop", cancel: true });
  await h.gb({ t: "beeptest-live", on: true });
  start.cd = 0;
  await h.gb(start);
  h.tx('Bangle.emit("HRM",{bpm:162,confidence:90})');
  await h.wait(4000);
  await h.gb({ t: "beeptest-live", on: true });
  h.tx('Bangle.emit("HRM",{bpm:171,confidence:90})');
  await h.wait(4950);
  await h.gb({ t: "beeptest-stop" });
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  await untilEnd(h, "beeptest.json", from);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: L2, at: 0 });
  await untilEnd(h, L2, from);
  await h.gb({ t: "beeptest-live", on: false });
  await h.wait(2000);
  return h.lines().filter(l => JSON.parse(l).package == PACKAGE);
}

test("tests/fixtures/watch-lines.txt is what the watch prints for the scripted exchange", async h => {
  const lines = await exchange(h);
  const ev = lines.map(l => JSON.parse(l).extra);
  // what the exchange is meant to show, so a change to it is noticed
  const states = ev.filter(e => e.event == "state");
  assert.eq(states.length, 8, "eight states");
  assert.eq(ev[1].del, D, "the deletion on the watch");
  assert(!ev[1].hist.startsWith("0:"), "a history");
  assert.eq(ev.filter(e => e.event == "logend").map(e => e.f), ["beeptest.json", A, B, "beeptest.json", L2]);
  assert.eq(ev.filter(e => e.f == B && e.event == "log").map(e => e.at).slice(0, 3), ["0", "1000", "2000"]);
  assert.eq(states.map(e => [e.m, e.gps, e.p]), [["20", "false", "0"], ["20", "false", "0"], ["15", "true", "1"],
    ["18", "false", "8.5+0.25"], ["18", "false", "8.5+0.25"], ["18", "false", "8.5+0.25"], ["18", "false", "8.5+0.25"],
    ["18", "false", "8.5+0.25"]], "the course and speeds, and the ones set");
  assert.eq(states.map(e => e.run), ["", "", "", "", L1, "", L2, ""], "the tests running");
  assert(states.every(e => e.live == "1"), "a watch with the live link");
  assert.eq(states.map(e => e.n), ["", N, "", "", "", "", "", ""], "only the sync's answer echoes its n");
  // the live events: idle when the Test page opens; the first test from its
  // countdown (t from -3) until it's cancelled; idle again (the page's
  // repeat); the second from its start until it's stopped and saved
  const live = ev.filter(e => e.event == "live");
  assert.eq(live.filter(e => e.st == "idle"), [{ event: "live", st: "idle", f: "", end: "" },
    { event: "live", st: "idle", f: L1, end: "cancelled" }, { event: "live", st: "idle", f: "", end: "" },
    { event: "live", st: "idle", f: L2, end: "saved" }]);
  const run = f => live.filter(e => e.st == "run" && e.f == f);
  assert.eq(run(L1)[0], { event: "live", st: "run", f: L1, m: "18", p: "8.5+0.25", gps: "false", t: "-3.00", bpm: "0", gs: "" });
  assert(run(L1).length >= 6 && run(L2).length >= 9, "every second: " + run(L1).length + ", " + run(L2).length);
  assert.eq(run(L2)[0].t, "0.00", "started at once");
  for (const r of [run(L1), run(L2)])
    for (let i = 1; i < r.length; i++) assert(r[i].t - r[i - 1].t <= 1.05, "a second apart: " + r.map(e => e.t));
  assert.eq(run(L2).slice(-1)[0].bpm, "171", "the heart rate");
  const hist = JSON.parse(ev.filter(e => e.f == "beeptest.json" && e.event == "log").slice(-1)[0].d);
  assert.eq([hist.length, hist[0].f, hist[0].m, hist[0].p, hist[0].l, hist[0].s], [3, L2, 18, [8.5, 0.25], 1, 1], "the saved test");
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
    "beeptest-stop": ["live", "state"]
  };
  const seen = {};
  for (const line of lines) {
    assert(/^\x10GB\(.*\)$/.test(line), "a GB() line: " + JSON.stringify(line));
    assert(/^[\x20-\x7e]*$/.test(line.slice(1)), "ASCII only, as Gadgetbridge sends ISO-8859-1: " + JSON.stringify(line));
    const m = JSON.parse(line.slice(4, -1));
    assert(/^beeptest-/.test(m.t), "a Beep Test message: " + m.t);
    seen[m.t] = 1;
    const from = ours(h).length;
    h.emu.tx(line + "\n");
    await h.wait(50);
    if (m.t == "beeptest-get") await untilEnd(h, String(m.f), from);
    const sent = ours(h).slice(from), got = sent.map(e => e.event);
    const want = answers[m.t] || ["state"];
    if (m.t == "beeptest-live" && m.on === false) assert.eq(got, [], "nothing for the Test page closing");
    else {
      assert(got.length && got.every(e => want.includes(e)), `${m.t} answered with ${want}: ${got}`);
      if (want[0] == "live") assert(got.includes("live"), `${m.t} answered with live: ${got}`);
    }
    if (m.t == "beeptest-start") {
      assert(got.includes("state"), "and state: " + got);
      assert(sent.some(e => e.event == "live" && e.st == "run" && e.m == String(m.m)), "the test started: " + JSON.stringify(sent));
      // the app opens, to show the countdown
      for (let i = 0; i < 50 && h.eval("global.__FILE__") != "beeptest.app.js"; i++) await h.wait(50);
      assert.eq(h.eval("global.__FILE__"), "beeptest.app.js", "the app opened");
      await h.wait(200);
    }
    if (m.t == "beeptest-sync" || m.t == "beeptest-set") assert.eq(sent[0].n, m.n || "", `${m.t}'s state echoes its n`);
  }
  for (const t of ["beeptest-sync", "beeptest-get", "beeptest-set", "beeptest-live", "beeptest-start", "beeptest-stop"])
    assert(seen[t], "a " + t + " line");
  assert(!h.eval(`require("beeptest").active()`), "the tests it started stopped");
  assert(!h.log.some(l => /GB Unknown/.test(l)), "none reached Android Integration");
  assert.eq(h.errors, []);
});
