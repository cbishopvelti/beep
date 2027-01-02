/* The sync with the Beep Test phone app (sync.js and the boot file's GB()),
   message by message, as docs/DEVELOPMENT.md "The watch link" lists them:
   beeptest-sync, beeptest-get and beeptest-set from the phone, and state,
   log, logend and busy back. Run: node tests/run.js tests/sync.test.js -v */
const zlib = require("zlib");
const { test, assert } = require("./harness");
const { BT, startAgo, timeAt, spyBuzz, spyMenu, menuItems, spyDraw, readFile, ours, untilEnd, makeLog, TABLES } = require("./helpers");

const meta = require("../metadata.json");
const crc = s => String(zlib.crc32(Buffer.from(s, "latin1")));
const A = "beeptest.1781344800.csv", B = "beeptest.1781258400.csv", C = "beeptest.1781172000.csv";

/* Three past tests on the watch, newest first, with their logs */
function threeResults(h) {
  const hist = [makeLog(h, 1781344800, 20, 400), makeLog(h, 1781258400, 15, 150), makeLog(h, 1781172000, 20, 30)];
  h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(hist)})`);
  return hist;
}
const exists = (h, f) => h.eval(`require("Storage").list(/\\.csv\\x01$/).indexOf(${JSON.stringify(f + "\x01")})>=0`);
const history = h => h.eval('require("Storage").readJSON("beeptest.json",1)');
const last = h => { const o = ours(h); return o[o.length - 1]; };

/* The pieces of f sent since `from`, checked: in order from `at`, each
   at most 1000 bytes with the right CRC, then logend. Returns the text. */
function joined(got, at) {
  const pieces = got.filter(e => e.event == "log");
  let pos = at || 0, text = "";
  for (const p of pieces) {
    assert.eq(p.at, String(pos), "pieces follow on");
    assert(p.d.length > 0 && p.d.length <= 1000, "a piece is 1 to 1000 bytes: " + p.d.length);
    assert.eq(p.crc, crc(p.d), "piece CRC at " + p.at);
    for (const k of ["f", "at", "crc", "d"]) assert.eq(typeof p[k], "string", k + " is a string");
    pos += p.d.length;
    text += p.d;
  }
  const end = got[got.length - 1];
  assert.eq([end.event, end.len], ["logend", String(pos)], "logend with the file's length");
  assert.eq(got.filter(e => e.event == "logend").length, 1, "one logend");
  return text;
}

// ---------- state ----------

test("sync with nothing on the watch: state with every extra, as strings", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync" });
  const s = last(h);
  assert.eq(s, { event: "state", v: meta.version, m: "20", gps: "false", run: "", hist: "0:0", del: "", n: "", p: "0", live: "1", police: "1", presets: "6", table: "1", alt: "1", altmax: "200", iv: "1", edit: "1", shift: "1", pause: "1", miss: "2", tm: "6", mt: "0", mw: "0", cd: "3", sn: "", bat: "0", chg: "1" });
  const m = h.sent().filter(m => m.t == "intent").pop();
  assert.eq([m.target, m.package, m.action], ["broadcastreceiver", "com.cbishopvelti.beep", "com.cbishopvelti.beep.WATCH"]);
});

test("state says the battery: its level and whether it's charging", async h => {
  await h.connect();
  h.tx("E.getBattery=function(){return 82};Bangle.isCharging=function(){return false}");
  await h.gb({ t: "beeptest-sync" });
  assert.eq([last(h).bat, last(h).chg], ["82", "0"]);
  h.tx("E.getBattery=function(){return 100};Bangle.isCharging=function(){return true}");
  await h.gb({ t: "beeptest-sync" });
  assert.eq([last(h).bat, last(h).chg], ["100", "1"]);
});

/* The history as the phone gets it: JSON (Storage.writeJSON leaves the
   quotes off keys, which serde_json refuses) */
const histJSON = h => h.eval('JSON.stringify(require("Storage").readJSON("beeptest.json"))');

test("state's hist is the history's length and CRC32, the same as zlib's", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-sync" });
  const text = histJSON(h);
  assert.eq(JSON.parse(text).length, 3, "strict JSON");
  assert.eq(last(h).hist, text.length + ":" + crc(text));
  // E.CRC32 is unsigned and equal to zlib's for a few bytes too
  for (const s of ["", "a", "hello world", "\n\t~{"])
    assert.eq(h.eval(`require("beeptest.sync").crc(${JSON.stringify(s)})`), crc(s), JSON.stringify(s));
  assert(+crc("a") > 2147483647, "a CRC over 2^31 stays positive");
});

test("state says which test is running and the settings", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:15,gps:true})');
  startAgo(h, 15, 30);
  await h.connect();
  await h.gb({ t: "beeptest-sync" });
  const run = h.eval(`require("Storage").readJSON("beeptest.state.json").file`);
  assert.eq([last(h).m, last(h).gps, last(h).run], ["15", "true", run]);
});

test("state is sent when a phone connects, a moment later", async h => {
  await h.connect();
  assert.eq(ours(h), [], "not straight away");
  await h.wait(3000);
  assert.eq(ours(h).map(e => e.event), ["state"]);
});

test("state is sent when a test starts, ends and is cancelled", async h => {
  await h.connect();
  startAgo(h, 20, 10);
  const run = h.eval(`require("Storage").readJSON("beeptest.state.json").file`);
  assert.eq([last(h).event, last(h).run], ["state", run], "on start");
  h.tx(`${BT}.stop(false)`);
  assert.eq([last(h).run, last(h).hist.split(":")[0] > 0], ["", true], "on stop, with the new result");
  startAgo(h, 20, 10);
  const n = ours(h).length;
  h.tx(`${BT}.cancel()`);
  assert.eq(ours(h).length, n + 1);
  assert.eq(last(h).run, "", "on cancel");
});

test("a test that ends by itself sends state too", async h => {
  await h.connect();
  startAgo(h, 20, 1311);
  await h.wait(30000);
  assert(!h.eval(`${BT}.active()`), "finished");
  assert.eq(last(h).run, "");
  assert.eq(history(h)[0].l, 21);
});

test("nothing is sent with no phone connected", async h => {
  threeResults(h);
  await h.gb({ t: "beeptest-sync", del: [C] });
  await h.gb({ t: "beeptest-set", m: 15 });
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(2000);
  startAgo(h, 20, 10);
  h.tx(`${BT}.stop(false)`);
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx('showMenu();MENU.Course.onchange(1)');
  assert.eq(h.sent(), []);
  assert(!exists(h, C), "the messages were still handled");
});

test("a phone that disconnects mid-transfer stops it", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(200);
  await h.disconnect();
  const n = ours(h).length;
  await h.wait(2000);
  assert.eq(ours(h).length, n);
  assert.eq(h.eval("global.SENT.length"), 0);
});

// ---------- beeptest-sync ----------

test("sync: deletes the results the phone deleted, history and log, then state", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-sync", del: [B, "beeptest.1700000000.csv"] });
  assert.eq(history(h).map(r => r.f), [A, C]);
  assert(!exists(h, B), "log deleted");
  assert(exists(h, A) && exists(h, C), "the others kept");
  const text = histJSON(h);
  assert.eq([last(h).event, last(h).hist, last(h).del], ["state", text.length + ":" + crc(text), ""],
    "a delete the phone asked for isn't reported back");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json",1)'), null);
});

test("sync: its state echoes the sync's n, and no other state does", async h => {
  threeResults(h);
  await h.connect();
  await h.wait(3500);
  assert.eq(ours(h).map(e => [e.event, e.n]), [["state", ""]], "unasked, on connecting");
  await h.gb({ t: "beeptest-sync", del: [C], n: "1781400000050" });
  assert.eq([last(h).event, last(h).n], ["state", "1781400000050"], "the answer");
  assert(!exists(h, C), "and the delete done");
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).n, "", "a sync without one");
  await h.gb({ t: "beeptest-set", m: 15 });
  assert.eq(last(h).n, "", "the answer to a set");
  startAgo(h, 20, 10);
  assert.eq([last(h).run != "", last(h).n], [true, ""], "a test starting");
  h.tx(`${BT}.stop(false)`);
  // Only digits, at most 20 of them, go back (the phone refuses a state
  // with anything else)
  for (const n of [1781400000050, "12a", "", "1".repeat(21), null, ["1"]]) {
    await h.gb({ t: "beeptest-sync", n: n });
    assert.eq(last(h).n, "", JSON.stringify(n));
  }
  await h.gb({ t: "beeptest-sync", n: "9".repeat(20) });
  assert.eq(last(h).n, "9".repeat(20));
  assert.eq(h.errors, []);
});

test("sync: never deletes the running test, nor anything but a log", async h => {
  threeResults(h);
  startAgo(h, 20, 30);
  const run = h.eval(`require("Storage").readJSON("beeptest.state.json").file`);
  await h.connect();
  await h.gb({ t: "beeptest-sync", del: [run, "beeptest.json", "beeptest.settings.json", "beeptest.state.json", "../" + A, 5, null] });
  assert(h.eval(`${BT}.active()`), "still running");
  assert(exists(h, run), "its log kept");
  assert.eq(history(h).length, 3);
  assert(h.eval('require("Storage").read("beeptest.state.json")!==undefined'));
  assert.eq(last(h).run, run);
});

test("sync: a deleted log the watch is sending ends its transfer with len -1", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(120);
  await h.gb({ t: "beeptest-sync", del: [A] });
  const got = await untilEnd(h, A);
  assert.eq(got[got.length - 1], { event: "logend", f: A, len: "-1" });
  const n = ours(h).length;
  await h.wait(500);
  assert.eq(ours(h).slice(n).filter(e => e.f == A), [], "nothing more of it");
});

// ---------- beeptest-get ----------

test("get: a long log arrives whole and byte-identical, in paced pieces", async h => {
  threeResults(h);
  const file = readFile(h, A);
  assert(file.length > 8000, "a long log: " + file.length);
  await h.connect();
  await h.gb({ t: "beeptest-get", f: A });
  // one piece a tick (50 ms), not all at once
  const early = ours(h).filter(e => e.event == "log").length;
  assert(early >= 1 && early <= 2, "pieces in the first 50 ms: " + early);
  await h.wait(200);
  const soon = ours(h).filter(e => e.event == "log").length;
  assert(soon >= 4 && soon <= 6, "pieces after 250 ms: " + soon);
  const got = await untilEnd(h, A);
  assert.eq(joined(got), file);
  assert.eq(got.filter(e => e.event == "log").length, Math.ceil(file.length / 1000));
});

test("get: from an offset, the rest of the log", async h => {
  threeResults(h);
  const file = readFile(h, A);
  await h.connect();
  for (const at of [2500, 1000, 7, file.length - 3]) {
    const from = ours(h).length;
    await h.gb({ t: "beeptest-get", f: A, at });
    const got = await untilEnd(h, A, from);
    assert.eq(got[0].at, String(at), "starts at " + at);
    assert.eq(joined(got, at), file.slice(at), "from " + at);
  }
});

test("get: from the end or past it, just logend with the length", async h => {
  threeResults(h);
  const len = readFile(h, B).length;
  await h.connect();
  for (const at of [len, len + 5000]) {
    const from = ours(h).length;
    await h.gb({ t: "beeptest-get", f: B, at });
    assert.eq(await untilEnd(h, B, from), [{ event: "logend", f: B, len: String(len) }], "at " + at);
  }
});

test("get: the history, from 0 and from an offset, matching state's hist", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-sync" });
  const [len, sum] = last(h).hist.split(":");
  let from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json" });
  const text = joined(await untilEnd(h, "beeptest.json", from));
  assert.eq([String(text.length), crc(text)], [len, sum]);
  assert.eq(JSON.parse(text).map(r => r.f), [A, B, C]);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 100 });
  assert.eq(joined(await untilEnd(h, "beeptest.json", from), 100), text.slice(100));
});

test("get: a file that isn't there answers logend with len -1", async h => {
  await h.connect();
  for (const f of ["beeptest.1700000000.csv", "beeptest.json", "beeptest.settings.json", "beeptest.state.json", "../x", "setting.json"]) {
    const from = ours(h).length;
    await h.gb({ t: "beeptest-get", f });
    assert.eq(await untilEnd(h, f, from), [{ event: "logend", f, len: "-1" }], f);
  }
});

test("get: a new get replaces one in progress", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(100);
  const from = ours(h).length;
  assert(ours(h).filter(e => e.f == A).length >= 2, "A had started");
  await h.gb({ t: "beeptest-get", f: B });
  const got = await untilEnd(h, B, from);
  assert.eq(joined(got), readFile(h, B));
  await h.wait(1000);
  assert(!ours(h).slice(from).some(e => e.f == A), "nothing more of A, not even logend");
});

test("get: while a test runs answers busy, even for another file", async h => {
  threeResults(h);
  startAgo(h, 20, 30);
  const run = h.eval(`require("Storage").readJSON("beeptest.state.json").file`);
  await h.connect();
  const from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: A });
  await h.gb({ t: "beeptest-get", f: run });
  await h.gb({ t: "beeptest-get", f: "beeptest.json" });
  await h.wait(1000);
  assert.eq(ours(h).slice(from), [{ event: "busy", f: A }, { event: "busy", f: run }, { event: "busy", f: "beeptest.json" }]);
});

test("get: a load() mid-transfer (back to the clock) sends state once the clock is up", async h => {
  threeResults(h);
  await h.connect();
  await h.wait(3000); // the connect's own state
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(150);
  const from = ours(h).length;
  const got = ours(h).filter(e => e.f == A).length;
  assert(got >= 2, "A had started: " + got);
  await h.load();
  await h.wait(1000);
  const after = ours(h).slice(from);
  assert.eq(after.map(e => e.event), ["state"], "state, and nothing more of A");
  assert(h.eval('require("Storage").read("beeptest.xfer")===undefined'), "the mark is gone");
  // The phone asks for the rest
  const at = ours(h).filter(e => e.f == A && e.event == "log").reduce((n, e) => n + e.d.length, 0);
  const from2 = ours(h).length;
  await h.gb({ t: "beeptest-get", f: A, at });
  assert.eq(joined(await untilEnd(h, A, from2), at), readFile(h, A).slice(at));
  // A load() with nothing being sent says nothing
  const n = ours(h).length;
  await h.load();
  await h.wait(1000);
  assert.eq(ours(h).length, n);
});

test("get: a test started mid-transfer stops it (busy), and its cues are on time", async h => {
  threeResults(h);
  await h.connect();
  spyBuzz(h);
  await h.gb({ t: "beeptest-get", f: A });
  await h.wait(100);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(20)`);
  const got = await untilEnd(h, A);
  assert.eq(got[got.length - 1], { event: "busy", f: A });
  const pieces = got.filter(e => e.event == "log").length;
  await h.wait(30000);
  assert.eq(ours(h).filter(e => e.event == "log").length, pieces, "no more pieces during the test");
  // the cues: the level's at the start (however many buzzes it has), then
  // one per 9 s shuttle (20 m at 8 km/h)
  const buzz = h.eval("BUZZ").map(b => +(b[0] - t0).toFixed(2));
  assert.eq(buzz.filter(t => t > 1).slice(0, 3), [9, 18, 27], "shuttle cues at 9, 18, 27 s: " + buzz);
});

test("pacing: the watch's timers run between pieces", async h => {
  threeResults(h);
  await h.connect();
  await h.gb({ t: "beeptest-get", f: A });
  h.tx("global.FIRED=[];setTimeout(function(){FIRED.push(getTime())},120);setInterval(function(){FIRED.push(getTime())},100)");
  const t0 = h.eval("getTime()");
  await h.wait(400);
  const fired = h.eval("FIRED").map(t => Math.round((t - t0) * 1000));
  const sentBy400 = ours(h).filter(e => e.event == "log").length;
  assert(sentBy400 < 10, "the transfer isn't over yet: " + sentBy400);
  [100, 120, 200, 300].forEach((want, i) => assert.near(fired[i], want, 15, `timer ${i} (${fired})`));
});

// ---------- beeptest-set ----------

test("set: saves the course and GPS, answers state", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 15, gps: true });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, gps: true });
  assert.eq([last(h).event, last(h).m, last(h).gps], ["state", "15", "true"]);
  await h.gb({ t: "beeptest-set", gps: false });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, gps: false }, "m left alone");
  // not a whole number of metres from 5 to 100
  for (const m of [4, 101, 17.5, "18", null, true, -20, [20]]) {
    await h.gb({ t: "beeptest-set", m });
    assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, gps: false }, "a bad m is ignored: " + JSON.stringify(m));
    assert.eq([last(h).event, last(h).m, last(h).gps], ["state", "15", "false"]);
  }
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(last(h).m, "20");
});

test("set: miss (Auto stop) 0 to 5, a bad one ignored; state says it, 2 unless set; start runs with it", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(last(h).miss, "2", "2 unless set");
  await h.gb({ t: "beeptest-set", miss: 0 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, miss: 0 });
  assert.eq(last(h).miss, "0");
  for (const miss of [6, -1, 1.5, "3", null, true]) {
    await h.gb({ t: "beeptest-set", miss });
    assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").miss'), 0, "a bad miss is ignored: " + JSON.stringify(miss));
  }
  await h.gb({ t: "beeptest-set", miss: 4 });
  assert.eq(last(h).miss, "4");
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, miss: 3, cd: 0 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 3);
  assert.eq(h.eval("MAG_USERS"), { beeptest: 1 });
  await h.gb({ t: "beeptest-stop", cancel: true });
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, miss: 0, cd: 0 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 0);
  assert.eq(h.eval("MAG_USERS"), {});
});

test("set: mt and mw (Auto stop counting in the whole test, warning only) true or false, a bad one ignored; state says them, \"0\" unless set; start and live carry them", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq([last(h).mt, last(h).mw], ["0", "0"], "off unless set");
  await h.gb({ t: "beeptest-set", mt: true, mw: true });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, mt: true, mw: true });
  assert.eq([last(h).mt, last(h).mw], ["1", "1"]);
  for (const v of [1, 0, "true", null, "1"]) {
    await h.gb({ t: "beeptest-set", mt: v, mw: v });
    assert.eq(h.eval('(function(s){return [s.mt,s.mw]})(require("Storage").readJSON("beeptest.settings.json"))'), [true, true], "ignored: " + JSON.stringify(v));
  }
  await h.gb({ t: "beeptest-set", mw: false });
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, miss: 3, mt: true, cd: 0 });
  assert.eq(h.eval('(function(s){return [s.ms,s.mt,s.mw]})(require("Storage").readJSON("beeptest.state.json",1))'), [3, 1, undefined]);
  const live = lives(h).pop();
  assert.eq([live.miss, live.mt, live.mw], ["3", "1", ""]);
  await h.gb({ t: "beeptest-stop", cancel: true });
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, miss: 2, mw: true, cd: 0 });
  assert.eq([lives(h).pop().mt, lives(h).pop().mw], ["1", "1"]);
  await h.gb({ t: "beeptest-stop", cancel: true });
});

test("set: tm (treadmill mode, its options, fixed incline and weight) a bad one ignored; state says it, \"6\" unless set; start runs with it, without turn detection; live says it", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(last(h).tm, "6", "off unless set (braking and air its options)");
  await h.gb({ t: "beeptest-set", tm: 7 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, tm: 7 });
  assert.eq(last(h).tm, "7");
  for (const tm of [8 * 152, 2048 * 20 + 7, -1, 1.5, true, "1", null]) {
    await h.gb({ t: "beeptest-set", tm });
    assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").tm'), 7, "a bad tm is ignored: " + JSON.stringify(tm));
  }
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 0 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json",1)');
  assert.eq([st.tm, st.ms], [7, 0], "Auto stop (2) is off on a treadmill");
  assert.eq(h.eval("MAG_USERS"), {});
  let l = ours(h).filter(e => e.event == "live").pop();
  assert.eq([l.tm, l.miss, l.late], ["7", "", ""]);
  await h.gb({ t: "beeptest-stop" });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.json",1)[0].tm'), 7, "the result says so");
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, tm: 6, cd: 0 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).tm'), null);
  assert.eq(h.eval("MAG_USERS"), { beeptest: 1 });
  l = ours(h).filter(e => e.event == "live").pop();
  assert.eq([l.tm, l.miss], ["", "2"]);
  await h.gb({ t: "beeptest-stop", cancel: true });
});

/* sn (from 0.0.25): the phone names each beeptest-set, and every state
   says the last one taken, whatever it answers, so the phone can tell which
   of its changes the settings in a state already include. */
test("set: sn is kept with the settings and every state says the last one; \"\" before the first; a bad one ignored; a change on the watch keeps it", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", tm: 7 });
  assert.eq(last(h).sn, "", "none yet");
  await h.gb({ t: "beeptest-set", tm: 15, sn: "1781400000001" });
  assert.eq([last(h).tm, last(h).sn], ["15", "1781400000001"]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { tm: 15, sn: "1781400000001" });
  // each answer says its own, in order
  const from = ours(h).length;
  await h.gb({ t: "beeptest-set", tm: 7, sn: "2" });
  await h.gb({ t: "beeptest-set", tm: 15, sn: "3" });
  await h.gb({ t: "beeptest-set", gps: true, sn: "4" });
  assert.eq(ours(h).slice(from).map(e => [e.tm, e.gps, e.sn]), [["7", "false", "2"], ["15", "false", "3"], ["15", "true", "4"]]);
  // a set without one, a sync's answer and a state sent unasked: still the last
  await h.gb({ t: "beeptest-set", gps: false });
  assert.eq([last(h).gps, last(h).sn], ["false", "4"]);
  await h.gb({ t: "beeptest-sync", del: [], n: "77" });
  assert.eq([last(h).n, last(h).sn], ["77", "4"]);
  h.tx('require("beeptest.sync").state()');
  await h.wait(100);
  assert.eq(last(h).sn, "4");
  for (const sn of [5, "5a", "", " 5", "-5", "1".repeat(21), null, true]) {
    await h.gb({ t: "beeptest-set", tm: 7, sn });
    assert.eq([last(h).tm, last(h).sn], ["7", "4"], "a bad sn is ignored, the rest taken: " + JSON.stringify(sn));
  }
  // kept across a load(), and by a change made in the app's menu
  h.tx("load()");
  await h.wait(500);
  await h.connect();
  await h.gb({ t: "beeptest-sync", del: [] });
  assert.eq(last(h).sn, "4");
  h.tx('(function(){var st=require("Storage"),s=st.readJSON("beeptest.settings.json");s.gps=true;st.writeJSON("beeptest.settings.json",s);require("beeptest.sync").state()})()');
  await h.wait(100);
  assert.eq([last(h).gps, last(h).sn], ["true", "4"], "changed on the watch since: the same sn, other settings");
});

test("live: miss and late while a test runs with Auto stop; a miss sends live at once; the result says late", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  h.tx(`${BT}.start(20,{ms:2,start:Date.now()-${Math.round(timeAt(h, 20, 2, 0) * 1000)}})`);
  await h.wait(100);
  let l = ours(h).filter(e => e.event == "live").pop();
  assert.eq([l.miss, l.late], ["2", ""], "can't tell turns yet");
  // a beep missed (the event the detector sends)
  const before = ours(h).length;
  h.tx(`Bangle.emit("beeptest",{type:"miss",data:{x:1,k:9}})`);
  await h.wait(50);
  assert.eq(ours(h).length, before + 1, "a live of its own");
  l = ours(h).pop();
  assert.eq([l.event, l.miss, l.late], ["live", "2", ""], "sent at once");
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{start:Date.now()-60000})`);
  await h.wait(1100);
  l = ours(h).filter(e => e.event == "live").pop();
  assert.eq([l.miss, l.late], ["", ""], "off");
});

/* Before 0.0.7, sync.js kept working with an engine from before the
   Speeds setting (no PROGS: no p in state, a p in beeptest-set ignored).
   The two are always installed together, and from 0.0.7 state always has
   p, as text, and live. */
test("set and state: state always has p, as text, and live", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 15, p: 1 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 1 });
  assert.eq([last(h).event, last(h).p, last(h).live], ["state", "1", "1"]);
  await h.gb({ t: "beeptest-set", p: [8.5, 0.25] });
  assert.eq([last(h).p, last(h).live], ["8.5+0.25", "1"]);
});

test("set and state: state says p and set takes a valid one", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).p, "0", "the standard speeds when none is set");
  await h.gb({ t: "beeptest-set", p: 2 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { p: 2 });
  assert.eq([last(h).event, last(h).p, last(h).m], ["state", "2", "20"]);
  // ignored, as a bad m is: past the end (3 is the police test, 4 is 8.5,
  // 9, 5 the police test on its printed times), not a whole number, not a number
  for (const p of [6, -1, 1.5, 3.5, "1", "3", "4", true, null]) {
    await h.gb({ t: "beeptest-set", p: p, gps: true });
    assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { p: 2, gps: true }, JSON.stringify(p));
    assert.eq(last(h).p, "2");
  }
  await h.gb({ t: "beeptest-set", m: 15, gps: false, p: 0 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { p: 0, gps: false, m: 15 });
  assert.eq([last(h).m, last(h).gps, last(h).p], ["15", "false", "0"]);
  // a p in the settings file the engine doesn't have reads as 0, as app.js reads it
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{p:7})');
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).p, "0");
});

test("set: the open app shows the new course on its start screen, and starts with it", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  spyDraw(h);
  await h.gb({ t: "beeptest-set", m: 15, gps: true });
  assert(h.eval("DRAWN").includes("15m"), "redrawn: " + h.eval("DRAWN"));
  assert.eq(h.eval("[settings.m,settings.gps]"), [15, true]);
  h.tx("startCountdown()");
  await h.wait(3100);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().gps]`), [15, true]);
});

test("set: the app's menu keeps its place, and the next start uses the new course", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("showMenu()");
  spyDraw(h);
  await h.gb({ t: "beeptest-set", m: 15 });
  assert.eq(h.eval("view"), "menu", "not taken back to the start screen");
  assert(!h.eval("DRAWN").includes("Tap to start"));
  h.tx('MENU["Start test"]()');
  await h.wait(3100);
  assert.eq(h.eval(`${BT}.status().m`), 15);
});

test("set: emits a beeptest settings event", async h => {
  await h.connect();
  h.tx('global.EV=[];Bangle.on("beeptest",function(e){EV.push(e.type)})');
  await h.gb({ t: "beeptest-set", gps: true });
  assert.eq(h.eval("EV"), ["settings"]);
});

// ---------- on the watch ----------

test("changing Course, Speeds or GPS speed in the app sends state", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("showMenu()");
  h.tx("MENU.Course.onchange(1)");
  assert.eq([last(h).event, last(h).m], ["state", "15"]);
  h.tx("MENU.Speeds.onchange(3)");
  assert.eq([last(h).event, last(h).p], ["state", "2"], "8.5, 9.5 is fourth");
  // 8.5, 9 (third): no p for a phone that hasn't said it knows it
  h.tx("MENU.Speeds.onchange(2)");
  assert.eq([last(h).event, "p" in last(h)], ["state", false]);
  h.tx('MENU["GPS speed"].onchange(true)');
  assert.eq(last(h).gps, "true");
});

test("set: the open app shows the new speeds on its start screen, and starts with them", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  spyDraw(h);
  await h.gb({ t: "beeptest-set", p: 1 });
  assert(h.eval("DRAWN").includes("8.0, 8.5, 9.0... km/h"), "redrawn: " + h.eval("DRAWN"));
  assert.eq(h.eval("settings.p"), 1);
  h.tx("startCountdown()");
  await h.wait(3100);
  assert.eq(h.eval(`[${BT}.status().p,${BT}.status().speed]`), [1, 8]);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert(/^start,\d+,-?\d+,20,1$/.test(readFile(h, st.file).split("\n")[0]), "the log's start line says the speeds");
});

/* Delete the i-th result from the app's Results menu, answering yes */
async function deleteInApp(h, i) {
  await h.load("beeptest.app.js");
  spyMenu(h);
  // past the result screen straight to its menu
  h.tx("showResult=function(r,back){back()};E.showPrompt=function(){return Promise.resolve(true)}");
  h.tx(`showEntry(${i})`);
  h.tx("MENU.Delete()");
  await h.wait(50);
}

test("deleting a result in the app records it and sends state", async h => {
  threeResults(h);
  await h.connect();
  await deleteInApp(h, 1);
  assert.eq(history(h).map(r => r.f), [A, C]);
  assert(!exists(h, B));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { del: [B] });
  assert.eq([last(h).event, last(h).del], ["state", B]);
  await deleteInApp(h, 0);
  assert.eq(last(h).del, B + "," + A, "newest last");
});

/* The app's Results screens open, with the phone deleting meanwhile */
async function openResults(h) {
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("global.SHOWN=[];showResult=function(r,back){SHOWN.push(r.f);back()};E.showPrompt=function(){return Promise.resolve(true)}");
}

test("deleting in the app after the phone deleted another leaves the phone's delete done", async h => {
  threeResults(h);
  await h.connect();
  await openResults(h);
  h.tx("showEntry(0)");
  assert.eq(h.eval("SHOWN"), [A]);
  // While A's menu shows, the phone deletes B
  await h.gb({ t: "beeptest-sync", del: [B] });
  assert.eq(history(h).map(r => r.f), [A, C]);
  h.tx("MENU.Delete()");
  await h.wait(50);
  assert.eq(history(h).map(r => r.f), [C], "B isn't back");
  assert(!exists(h, A) && !exists(h, B) && exists(h, C));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { del: [A] });
});

test("deleting in the app what the phone deleted meanwhile writes nothing back", async h => {
  threeResults(h);
  await h.connect();
  await openResults(h);
  h.tx("showEntry(1)");
  await h.gb({ t: "beeptest-sync", del: [B] });
  h.tx("MENU.Delete()");
  await h.wait(50);
  assert.eq(history(h).map(r => r.f), [A, C]);
  assert(exists(h, A) && exists(h, C));
});

test("the Results list opens the result tapped after the phone deleted one above it", async h => {
  threeResults(h);
  await h.connect();
  await openResults(h);
  h.tx("showHistory()");
  const items = h.eval("Object.keys(MENU).filter(function(k){return k!==''})");
  assert.eq(items.length, 3);
  await h.gb({ t: "beeptest-sync", del: [A] });
  h.tx(`MENU[${JSON.stringify(items[1])}]()`);
  assert.eq(h.eval("SHOWN"), [B], "B, not C");
  h.tx("MENU.Delete()");
  await h.wait(50);
  assert.eq(history(h).map(r => r.f), [C]);
  // A result from before the logs (no f) is still found by its place
  h.tx('require("Storage").writeJSON("beeptest.json",[{t:1781344800000,m:20,l:3,s:2,d:500,dur:200,max:150,avg:130}])');
  h.tx("SHOWN=[];showEntry(0)");
  assert.eq(h.eval("SHOWN"), [null]);
  h.tx("MENU.Delete()");
  await h.wait(50);
  assert.eq(history(h), []);
});

test("deletions on the watch: the last 30 are kept, newest last, each once", async h => {
  await h.connect();
  const names = [];
  for (let i = 0; i < 33; i++) names.push(`beeptest.${1781000000 + i}.csv`);
  h.tx(`(function(){var s=require("beeptest.sync");${JSON.stringify(names)}.forEach(function(f){s.deleted(f)});s.deleted(${JSON.stringify(names[10])})})()`);
  const del = h.eval('require("Storage").readJSON("beeptest.sync.json").del');
  const want = names.slice(3).filter(f => f != names[10]).concat([names[10]]);
  assert.eq(del, want);
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).del, want.join(","));
});

test("the App Loader's Delete records the deletion too", async h => {
  threeResults(h);
  // Run interface.html's own script, with the App Loader's Util and Puck
  // talking to the emulator
  const html = require("fs").readFileSync(require("path").join(__dirname, "..", "interface.html"), "utf8");
  const script = [...html.matchAll(/<script>([^]*?)<\/script>/g)].map(m => m[1]).join("\n");
  const page = {
    document: { getElementById: () => ({ addEventListener() {}, innerHTML: "", checked: false }) },
    confirm: () => true,
    Util: {
      showModal() {}, hideModal() {},
      eraseStorageFile: (f, cb) => { h.tx(`require("Storage").open(${JSON.stringify(f)},"r").erase()`); cb(); }
    },
    Puck: { eval: (js, cb) => cb(h.eval(js)) },
    BeepLog: {}
  };
  const run = new Function(...Object.keys(page), script + "\nreturn erase;");
  const erase = run(...Object.values(page));
  erase(B);
  assert.eq(history(h).map(r => r.f), [A, C]);
  assert(!exists(h, B));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { del: [B] });
});

// ---------- any course, custom speeds ----------

const settingsFile = h => h.eval('require("Storage").readJSON("beeptest.settings.json",1)');

test("set: any course and custom speeds, kept as cm and cp too; state says them", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 18, gps: false, p: [8.5, 0.25] });
  assert.eq(settingsFile(h), { m: 18, cm: 18, gps: false, p: [8.5, 0.25], cp: [8.5, 0.25] });
  assert.eq([last(h).event, last(h).m, last(h).p], ["state", "18", "8.5+0.25"]);
  // back to a standard course and speeds: the custom ones are remembered
  await h.gb({ t: "beeptest-set", m: 20, p: 1 });
  assert.eq(settingsFile(h), { m: 20, cm: 18, gps: false, p: 1, cp: [8.5, 0.25] });
  assert.eq([last(h).m, last(h).p], ["20", "1"]);
  await h.gb({ t: "beeptest-set", m: 100, p: [10, 0] });
  assert.eq([last(h).m, last(h).p], ["100", "10+0"]);
  await h.gb({ t: "beeptest-set", m: 5, p: [3, 5] });
  assert.eq([last(h).m, last(h).p], ["5", "3+5"]);
  // rounded to 2 decimals
  await h.gb({ t: "beeptest-set", p: [8.504, 0.255] });
  assert.eq([settingsFile(h).p, last(h).p], [[8.5, 0.26], "8.5+0.26"]);
});

test("set: a bad custom progression is ignored, field by field", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 18, p: [8.5, 0.25] });
  for (const p of [[2.99, 0], [25.01, 0], [8, -0.01], [8, 5.01], [8], [8, 0.5, 1], ["8", 0.5], [8, null], [], {}, "8.5+0.25", [[8, 1], 1]]) {
    await h.gb({ t: "beeptest-set", p, gps: true });
    assert.eq(settingsFile(h), { m: 18, cm: 18, p: [8.5, 0.25], cp: [8.5, 0.25], gps: true }, JSON.stringify(p));
    assert.eq([last(h).event, last(h).p, last(h).m], ["state", "8.5+0.25", "18"]);
  }
  assert.eq(h.errors, []);
});

test("set: the police test (p 3) is on 15 m, whatever m says; another course alone is the standard speeds", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1 }); // (the phone knows it)
  await h.gb({ t: "beeptest-set", m: 18, p: 3, gps: false });
  assert.eq(settingsFile(h), { m: 15, gps: false, p: 3 }, "15 m, and 18 m isn't kept as a custom course");
  assert.eq([last(h).event, last(h).m, last(h).p, last(h).police], ["state", "15", "3", "1"]);
  await h.gb({ t: "beeptest-set", gps: true });
  assert.eq(settingsFile(h), { m: 15, gps: true, p: 3 }, "GPS alone leaves it");
  await h.gb({ t: "beeptest-set", m: 15 });
  assert.eq([last(h).m, last(h).p], ["15", "3"]);
  // a course alone that isn't 15 m: as the app's Course, the standard speeds
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(settingsFile(h), { m: 20, gps: true, p: 0 });
  assert.eq([last(h).m, last(h).p], ["20", "0"]);
  await h.gb({ t: "beeptest-set", m: 40, p: 3 });
  assert.eq([last(h).m, last(h).p], ["15", "3"]);
  await h.gb({ t: "beeptest-set", m: 18 });
  assert.eq(settingsFile(h), { m: 18, gps: true, p: 0, cm: 18 }, "18 m now is a custom course");
  await h.gb({ t: "beeptest-set", p: 3 });
  assert.eq(settingsFile(h), { m: 15, gps: true, p: 3, cm: 18 });
  // a settings file with the police test on another course reads as 15 m
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:3})');
  await h.gb({ t: "beeptest-sync" });
  assert.eq([last(h).m, last(h).p], ["15", "3"]);
});

/* A phone app from before the police test refuses a whole state with a p
   it doesn't know (so nothing would sync at all): the watch leaves its p 3
   out of state, which such a phone reads as a watch with only the standard
   speeds, until a phone says it knows the police test (beeptest-sync's
   police 1), which the watch keeps for good. Every other p goes as ever. */
test("state: the police test's p only once a phone has said it knows it, kept across a load()", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 20, p: 1 });
  assert.eq(last(h).p, "1", "a p every phone knows goes");
  await h.gb({ t: "beeptest-set", p: 3 });
  let s = last(h);
  assert.eq([s.event, s.m, "p" in s, s.police, s.live], ["state", "15", false, "1", "1"], JSON.stringify(s));
  assert.eq(settingsFile(h), { m: 15, p: 3 }, "the police test all the same");
  // a sync from an older phone (no police) changes nothing
  await h.gb({ t: "beeptest-sync", n: "7" });
  assert.eq([last(h).n, "p" in last(h)], ["7", false]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json",1)'), null, "nothing written");
  // the phone says it knows it: p "3" from now on, kept in beeptest.sync.json with the deletes
  threeResults(h);
  h.tx(`require("beeptest.sync").deleted(${JSON.stringify(C)})`);
  await h.gb({ t: "beeptest-sync", police: 1, n: "8" });
  assert.eq([last(h).n, last(h).p, last(h).del], ["8", "3", C]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { del: [C], police: 1 });
  h.tx(`require("beeptest.sync").deleted(${JSON.stringify(B)})`);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { del: [C, B], police: 1 }, "a delete keeps it");
  await h.load();
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).p, "3", "after a load(), and a sync without it");
  assert.eq(h.errors, []);
});

/* 8.5, 9.0, 9.5... (p 4, from 0.0.9) goes the same way, through presets,
   which covers the next preset too: state says how many presets the watch
   has (presets "6"), a phone how many it knows (beeptest-sync's presets 5),
   and state leaves out a p from past what the phone has said (the police
   phone, the police build, says only police 1: p 0 to 3). */
test("state: p 4 only once a phone has said it knows 5 presets; police 1 alone is 4", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 18, p: 4 });
  assert.eq(settingsFile(h), { m: 18, cm: 18, p: 4 }, "any course, as the other speeds");
  let s = last(h);
  assert.eq([s.event, s.m, "p" in s, s.presets, s.police], ["state", "18", false, "6", "1"], JSON.stringify(s));
  // a phone from the police build: the police test, not p 4
  await h.gb({ t: "beeptest-sync", police: 1, n: "1" });
  assert.eq([last(h).n, "p" in last(h)], ["1", false]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1 });
  await h.gb({ t: "beeptest-set", p: 3 });
  assert.eq(last(h).p, "3", "the police test goes to it");
  await h.gb({ t: "beeptest-set", m: 20, p: 4 });
  assert(!("p" in last(h)), "p 4 doesn't");
  // presets that aren't a count change nothing
  for (const presets of ["5", 5.5, -1, 1e9, null, [5]]) await h.gb({ t: "beeptest-sync", presets: presets });
  assert(!("p" in last(h)));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1 });
  // this phone: p "4" from now on, kept for good; fewer said later doesn't take it back
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, n: "2" });
  assert.eq([last(h).n, last(h).p, last(h).m], ["2", "4", "20"]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5 });
  await h.gb({ t: "beeptest-sync", police: 1, presets: 4 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5 });
  threeResults(h);
  h.tx(`require("beeptest.sync").deleted(${JSON.stringify(C)})`);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, del: [C] }, "a delete keeps it");
  await h.load();
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).p, "4", "after a load(), and a sync without it");
  // a phone that knows more than the watch: the watch's own p as ever
  await h.gb({ t: "beeptest-sync", presets: 9 });
  await h.gb({ t: "beeptest-set", p: 3 });
  assert.eq(last(h).p, "3");
  assert.eq(h.errors, []);
});

/* The police test on its printed times (p 5, from 0.0.24) the same way: a
   phone that knows 5 presets doesn't see it, one that knows 6 does; set
   puts the course to 15 m, as for p 3. */
test("state and set: p 5, the police test on its printed times, once a phone knows 6 presets", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5 });
  await h.gb({ t: "beeptest-set", m: 20, p: 5 });
  assert.eq(settingsFile(h), { m: 15, p: 5 }, "on 15 m");
  assert(!("p" in last(h)), "not to a phone that knows 5");
  await h.gb({ t: "beeptest-sync", police: 1, presets: 6 });
  assert.eq([last(h).p, last(h).m], ["5", "15"]);
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(settingsFile(h), { m: 20, p: 0 }, "another course: the standard speeds");
  assert.eq(h.errors, []);
});

test("set and start: p 4 from the phone on 20, 15 and 18 m, its speeds and the rule's shuttles", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5 });
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-set", m: 15, p: 4, gps: true });
  assert.eq(settingsFile(h), { m: 15, gps: true, p: 4 });
  assert.eq([last(h).m, last(h).p], ["15", "4"]);
  // another course alone keeps it (only the police test is tied to 15 m)
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(settingsFile(h), { m: 20, gps: true, p: 4 });
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-start", m: 18, p: 4, gps: false, cd: 2 });
  assert.eq(settingsFile(h), { m: 18, gps: false, p: 4, cm: 18 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [18, 4]);
  assert.eq(lives(h).pop(), { event: "live", st: "run", f: st.file, m: "18", p: "4", gps: "false", t: "-2.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert.eq(readFile(h, st.file).split("\n")[0].split(",").slice(3), ["18", "4"], "the start line");
  await h.wait(2500);
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.speed, s.shuttles, s.p], [1, 8.5, Math.floor(60 / (18 * 3.6 / 8.5)) + 1, 4]);
  await h.gb({ t: "beeptest-stop", cancel: true });
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.errors, []);
});

test("start: the police test from the phone with m 18 runs on 15 m by its table, to 17.14, and its log comes through get", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1 });
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-start", m: 18, p: 3, gps: false, cd: 3 });
  assert.eq(settingsFile(h), { m: 15, gps: false, p: 3 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [15, 3]);
  const first = lives(h)[lives(h).length - 1];
  assert.eq(first, { event: "live", st: "run", f: st.file, m: "15", p: "3", gps: "false", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  const state = ours(h).filter(e => e.event == "state").pop();
  assert.eq([state.run, state.m, state.p, state.police], [st.file, "15", "3", "1"]);
  // the whole test, the phone's Test page saying so every 5 s
  for (let t = 0; t < 830 && h.eval(`${BT}.active()`); t += 5) {
    await h.wait(5000);
    await h.gb({ t: "beeptest-live", on: true });
    ours(h); // (takes them off the watch, whose RAM they'd fill)
  }
  assert(!h.eval(`${BT}.active()`), "ended by itself after level 17");
  const run = lives(h).filter(e => e.st == "run" && e.f == st.file);
  assert(run.length > 600, "live every second: " + run.length);
  assert(run.every(e => e.m == "15" && e.p == "3"), "15 m, the police test");
  assert.eq(lives(h).filter(e => e.st == "idle" && e.f), [{ event: "live", st: "idle", f: st.file, end: "saved" }]);
  assert.eq(ours(h).filter(e => e.event == "state").pop().run, "");
  const res = history(h)[0];
  assert.eq([res.f, res.m, res.p, res.l, res.s, res.d], [st.file, 15, 3, 17, 14, 2670]);
  // the result screen says it (the app was open)
  assert.eq(h.eval("view"), "result");
  // then the phone fetches the history and the log
  let from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: "beeptest.json", at: 0 });
  const hist = JSON.parse(joined(await untilEnd(h, "beeptest.json", from)));
  assert.eq([hist[0].m, hist[0].p, hist[0].l, hist[0].s], [15, 3, 17, 14]);
  from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: st.file, at: 0 });
  const log = joined(await untilEnd(h, st.file, from, 120000));
  assert.eq(log, readFile(h, st.file), "the log, byte for byte");
  assert.eq(log.split("\n")[0].split(",").slice(3), ["15", "3"], "the start line: 15 m, the police test");
  assert(/^end,813\.2,17,14,2670,/m.test(log), "the end line: " + log.split("\n").slice(-2)[0]);
});

test("set: numbers as any JSON writes them (8.0, 0.50, 1e1) read the same", async h => {
  await h.connect();
  h.emu.tx('\x10GB({"t":"beeptest-set","m":18.0,"gps":false,"p":[8.0,0.50]})\n');
  await h.wait(50);
  assert.eq([last(h).m, last(h).p], ["18", "8+0.5"]);
  h.emu.tx('\x10GB({"t":"beeptest-set","m":2e1,"p":[1e1,0.0]})\n');
  await h.wait(50);
  assert.eq([last(h).m, last(h).p], ["20", "10+0"]);
});

// ---------- the live link ----------

const lives = h => ours(h).filter(e => e.event == "live");
const lastLive = h => { const l = lives(h); return l[l.length - 1]; };
const IDLE = { event: "live", st: "idle", f: "", end: "" };

test("live: answered now; with no test, nothing more", async h => {
  await h.connect();
  await h.wait(3500);
  const from = ours(h).length;
  await h.gb({ t: "beeptest-live", on: true });
  assert.eq(ours(h).slice(from), [IDLE]);
  await h.wait(5000);
  assert.eq(ours(h).length, from + 1, "nothing periodic with no test");
  await h.gb({ t: "beeptest-live" });
  await h.gb({ t: "beeptest-live", on: "yes" });
  assert.eq(ours(h).length, from + 1, "an on that isn't true or false is ignored");
});

test("live: a test counting down and running, every second, with its course, speeds, time and heart rate", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  h.tx(`${BT}.start(18,{gps:true,p:[8.5,0.25],start:Date.now()+3000})`);
  const f = h.eval(`${BT}.status().f`);
  await h.wait(50);
  assert.eq(lastLive(h), { event: "live", st: "run", f, m: "18", p: "8.5+0.25", gps: "true", t: "-3.00", bpm: "0", gs: "", miss: "", late: "", tm: "", ps: "", mt: "", mw: "" }, "on arming");
  h.tx('Bangle.emit("HRM",{bpm:149.6,confidence:90});Bangle.emit("GPS",{fix:1,speed:8.47,lat:51.5,lon:-0.1})');
  await h.wait(4000);
  const run = lives(h).filter(e => e.st == "run");
  const t = run.map(e => +e.t);
  assert(t.length >= 5, "every second, and at the start: " + t);
  assert(t.includes(0), "one at the start: " + t);
  for (let i = 1; i < t.length; i++) assert(t[i] > t[i - 1] && t[i] - t[i - 1] <= 1.05, "a second apart: " + t);
  assert(run.every(e => /^-?\d+\.\d\d$/.test(e.t)), "2 decimals");
  assert.eq([lastLive(h).bpm, lastLive(h).gs], ["150", "8.5"]);
  // whatever the GPS says, 1 decimal (the phone shows none it can't use)
  h.tx('Bangle.emit("GPS",{fix:1,speed:1234.56,lat:51.5,lon:-0.1})');
  await h.wait(1000);
  assert.eq(lastLive(h).gs, "1234.6", "a GPS glitch");
  h.tx('Bangle.emit("GPS",{fix:0,speed:NaN,lat:NaN,lon:NaN})');
  await h.wait(1000);
  assert.eq(lastLive(h).gs, "", "no fix");
  h.tx(`${BT}.stop(false)`);
  await h.wait(50);
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "saved" }, "on stopping");
  assert.eq(ours(h).filter(e => e.event == "state").pop().run, "", "and state, as before");
  const n = ours(h).length;
  await h.wait(3000);
  assert.eq(ours(h).length, n, "nothing more");
});

test("live: no GPS speed with GPS off; a cancel says so", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  startAgo(h, 20, 30);
  const f = h.eval(`${BT}.status().f`);
  h.tx('Bangle.emit("GPS",{fix:1,speed:8.47,lat:51.5,lon:-0.1})');
  await h.wait(1100);
  assert.eq([lastLive(h).gps, lastLive(h).gs, lastLive(h).p], ["false", "", "0"]);
  h.tx(`${BT}.cancel()`);
  await h.wait(50);
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "cancelled" });
});

test("live: stops 15 s after the phone last said so, on on:false, and on a disconnect", async h => {
  await h.connect();
  startAgo(h, 20, 30);
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(10000);
  await h.gb({ t: "beeptest-live", on: true }); // the page's repeat
  await h.wait(10000);
  let n = lives(h).length;
  assert(n >= 20, "still going after 20 s: " + n);
  await h.wait(6000);
  n = lives(h).length;
  await h.wait(3000);
  assert.eq(lives(h).length, n, "15 s after the last");
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(3000);
  assert(lives(h).length >= n + 3, "on again");
  await h.gb({ t: "beeptest-live", on: false });
  n = lives(h).length;
  await h.wait(3000);
  assert.eq(lives(h).length, n, "off");
  await h.gb({ t: "beeptest-live", on: true });
  await h.disconnect();
  await h.connect();
  n = lives(h).length;
  await h.wait(3000);
  assert.eq(lives(h).length, n, "a disconnect ends it");
  // after 15 s quiet, a test ending sends nothing either
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(16000);
  n = lives(h).length;
  h.tx(`${BT}.stop(false)`);
  await h.wait(100);
  assert.eq(lives(h).length, n);
});

// ---------- beeptest-shift ----------

test("shift: moves a countdown's start, answers live with sh; the buzzes, the live and the log follow", async h => {
  await h.load("beeptest.app.js");
  await h.connect();
  spyBuzz(h);
  await h.gb({ t: "beeptest-live", on: true });
  const t0 = h.eval("getTime()");
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 3 });
  const f = h.eval(`${BT}.status().f`);
  assert.eq(ours(h).filter(e => e.event == "state").pop().shift, "1", "state says it takes beeptest-shift");
  await h.wait(350);
  // 0.4 s into the countdown, 0.3 s sooner: 2.3 s to go
  await h.gb({ t: "beeptest-shift", d: -0.3, n: 1 });
  const first = lastLive(h);
  assert.near(+first.t, -2.3, 0.011, "live's t, by the moved start");
  assert.eq(first, { event: "live", st: "run", f, m: "20", p: "0", gps: "false", t: first.t, bpm: "0", gs: "", sh: "1:-0.30", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert.near(h.eval(`${BT}.status().t`), -2.25, 0.02, "the test's own time");
  // later again (0.1 s back), and one that isn't a move
  await h.gb({ t: "beeptest-shift", d: 0.1, n: 2 });
  assert.eq(lastLive(h).sh, "2:0.10");
  assert.near(+lastLive(h).t, -2.35, 0.011);
  await h.gb({ t: "beeptest-shift", d: 0, n: 3 });
  assert.eq(lastLive(h).sh, "3:0.00");
  assert.near(+lastLive(h).t, -2.3, 0.011);
  await h.wait(3000);
  // the countdown's buzzes on its whole seconds, by the moved start (2.8 s
  // after the phone's message), then the start's
  const buzz = h.eval("BUZZ").map(b => +(b[0] - t0).toFixed(2));
  [0, 0.8, 1.8, 2.8].forEach((at, i) => assert.near(buzz[i], at, 0.02, "the buzzes: " + buzz));
  // live a second after the last answer, and at the start
  const t = lives(h).filter(e => e.st == "run" && !e.sh).map(e => +e.t);
  [-3, -1.3, -0.3, 0].forEach((at, i) => assert.near(t[i], at, 0.011, "live: " + t));
  // the log's start line, and the moves as changes of the clock: the
  // start they add up to is the result's
  const log = readFile(h, f).split("\n");
  assert.eq(log.slice(1, 3), ["clock,-0.300", "clock,0.100"], "the log: " + log.slice(0, 4));
  await h.gb({ t: "beeptest-stop" });
  assert.near(history(h)[0].t, +log[0].split(",")[1] - 200, 2, "the result's start");
});

test("shift: a start moved off the whole millisecond still starts once", async h => {
  await h.load("beeptest.app.js");
  await h.connect();
  spyBuzz(h);
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 3 });
  const f = h.eval(`${BT}.status().f`);
  await h.wait(100);
  await h.gb({ t: "beeptest-shift", d: -0.08, n: 1 });
  await h.wait(6000);
  // one sample a second from the start, and the start's three buzzes once
  const samples = readFile(h, f).split("\n").slice(2).filter(l => l).map(l => l.split(",")[0]);
  assert.eq(samples, ["0.0", "1.0", "2.0", "3.0"], "the log");
  assert.eq(h.eval("BUZZ").filter(b => b[1] == 250).length, 3, "the start's buzzes");
  const go = lives(h).filter(e => Math.abs(+e.t) < 0.05);
  assert.eq(go.length, 1, "one live at the start: " + go.map(e => e.t));
  assert(!/^-/.test(go[0].t), "never -0.00: " + go[0].t);
  await h.gb({ t: "beeptest-stop" });
  await h.wait(3000);
});

test("shift: nothing is moved once the test has started, past its start, out of range or with no test", async h => {
  await h.load("beeptest.app.js");
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  // no test: live says so, with sh
  await h.gb({ t: "beeptest-shift", d: -0.2, n: 4 });
  assert.eq(lastLive(h), { event: "live", st: "idle", f: "", end: "", sh: "4:0" });
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 3 });
  // out of range, not a number, past the start (2.8 s to go)
  for (const d of [-2.5, 2.01, "0.1", null, undefined, -2.8, -2.0])
    await h.gb({ t: "beeptest-shift", d, n: 5 });
  assert.eq(lives(h).slice(-7).map(e => e.sh), ["5:0", "5:0", "5:0", "5:0", "5:0", "5:0", "5:-2.00"]);
  assert.near(h.eval(`${BT}.status().t`), -0.6, 0.02, "moved once, by 2 s");
  // an n that isn't a whole number from 0 to 999 is 0
  await h.gb({ t: "beeptest-shift", d: 0.1, n: "7" });
  assert.eq(lastLive(h).sh, "0:0.10");
  await h.gb({ t: "beeptest-shift", d: 0.1, n: 1000 });
  assert.eq(lastLive(h).sh, "0:0.10");
  await h.wait(1500);
  const before = h.eval(`${BT}.status().t`);
  assert(before > 0, "started: " + before);
  await h.gb({ t: "beeptest-shift", d: -0.5, n: 6 });
  assert.eq(lastLive(h).sh, "6:0", "running: not moved");
  assert.near(h.eval(`${BT}.status().t`), before + 0.05, 0.02);
});

// ---------- beeptest-pause and beeptest-resume ----------

const psOf = h => lastLive(h).ps;

test("pause: no buzzes or samples, the test where it was, its clock running on; resume goes on from there, the log's clock moved", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  assert.eq((await h.gb({ t: "beeptest-sync" }), ours(h).filter(e => e.event == "state").pop().pause), "1", "state says it can");
  await h.gb({ t: "beeptest-live", on: true });
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  const f = h.eval(`${BT}.status().f`);
  await h.gb({ t: "beeptest-live", on: true });
  assert.eq(psOf(h), "", "never paused");
  await h.wait(1000); // (the start's buzzes)
  spyBuzz(h);
  const at = h.eval(`${BT}.status().t`);
  await h.gb({ t: "beeptest-pause", n: 1, at: +at.toFixed(2) });
  assert.eq(psOf(h), "1:" + at.toFixed(2));
  const samples = () => readFile(h, f).split("\n").filter(l => /^\d/.test(l)).map(l => +l.split(",")[0]);
  const n = samples().length;
  // two shuttles' time: nothing, but live says its clock goes on
  await h.wait(14000);
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(1000);
  assert.eq(h.eval("BUZZ").length, 0, "no buzzes");
  assert.eq(samples().length, n, "no samples");
  assert.near(+lastLive(h).t, at + 15, 1.1);
  let s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.paused], [3, 2, true]);
  assert.near(s.t, at, 0.01);
  // again (the phone didn't hear): nothing changes
  await h.gb({ t: "beeptest-pause", n: 1, at: 1 });
  assert.eq(psOf(h), "1:" + at.toFixed(2));
  const d = +(h.eval(`${BT}.info().t`) - at).toFixed(2);
  await h.gb({ t: "beeptest-resume", n: 1, d });
  assert.eq(psOf(h), "1:");
  assert.near(h.eval(`${BT}.status().t`), at, 0.1, "from where it was paused");
  // told twice: moved once
  await h.gb({ t: "beeptest-resume", n: 1, d });
  assert.near(h.eval(`${BT}.status().t`), at, 0.2);
  assert.eq(readFile(h, f).split("\n").filter(l => /^clock/.test(l)), ["clock," + d.toFixed(3)]);
  // the next buzz is that shuttle's, when it would have been
  const left = h.eval(`${BT}.status().left`);
  await h.wait(left * 1000 + 200);
  assert.eq(h.eval("BUZZ").length, 1);
  s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.paused], [3, 3, false]);
  const after = samples().slice(n);
  assert(after.length >= 3 && after.every(t => t >= at && t < at + 9), "samples again: " + after);
  // the next pause
  await h.gb({ t: "beeptest-pause", n: 2 });
  assert(/^2:\d/.test(psOf(h)), psOf(h));
});

test("resume with d 0: where it would be by now; stop while paused saves as of the pause; one lost is made up for", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-live", on: true });
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  const at = h.eval(`${BT}.status().t`);
  await h.gb({ t: "beeptest-pause", n: 1, at });
  await h.wait(8000);
  await h.gb({ t: "beeptest-resume", n: 1, d: 0 });
  assert.near(h.eval(`${BT}.status().t`), at + 8, 0.2);
  assert.eq(h.eval(`${BT}.status().shuttle`), 3);
  // pause 2 never came: its resume moves the start all the same
  await h.gb({ t: "beeptest-resume", n: 2, d: 5 });
  assert.eq(psOf(h), "2:");
  assert.near(h.eval(`${BT}.status().t`), at + 3, 0.3);
  // not a pause: ignored
  for (const e of [{ n: 0 }, { n: "3" }, {}, { n: 2 }]) await h.gb(Object.assign({ t: "beeptest-pause" }, e));
  for (const e of [{ n: 3 }, { n: 3, d: -1 }, { n: 3, d: "1" }, { n: 3, d: 1e6 }]) await h.gb(Object.assign({ t: "beeptest-resume" }, e));
  assert.eq(h.eval(`${BT}.status().paused`), false);
  const t = h.eval(`${BT}.status().t`);
  await h.gb({ t: "beeptest-pause", n: 3, at: t });
  await h.wait(20000);
  await h.gb({ t: "beeptest-stop" });
  assert.eq([history(h)[0].l, history(h)[0].s, history(h)[0].dur], [3, 2, Math.round(t)]);
});

test("pause: its heart rate is the log's when it's rejoined, as if it had never been paused, and not when it goes on from the pause", async h => {
  const beat = async (bpm, n) => { for (let i = 0; i < n; i++) { h.tx(`Bangle.emit("HRM",{bpm:${bpm},confidence:90})`); await h.wait(1000); } };
  for (const rejoin of [true, false]) {
    await h.connect();
    await h.load("beeptest.app.js");
    h.tx(`${BT}.start(20,{start:Date.now()})`);
    const f = h.eval(`${BT}.status().f`);
    await beat(150, 10);
    const at = h.eval(`${BT}.status().t`);
    await h.gb({ t: "beeptest-pause", n: 1, at });
    await beat(180, 20);
    assert.eq(h.eval(`${BT}.status().bpm`), 180, "still read");
    const d = rejoin ? 0 : +(h.eval(`${BT}.info().t`) - at).toFixed(2);
    await h.gb({ t: "beeptest-resume", n: 1, d });
    await beat(160, 5);
    await h.gb({ t: "beeptest-stop" });
    const s = readFile(h, f).split("\n").filter(l => /^\d/.test(l)).map(l => l.split(",").map(Number));
    const r = history(h)[0], of = bpm => s.filter(x => x[1] == bpm).length;
    assert(s.every((x, i) => !i || (x[0] >= s[i - 1][0] - 0.01 && x[0] - s[i - 1][0] < 2.1)), "no hole: " + s.map(x => x[0]));
    if (!rejoin) { assert.eq([of(180), r.max], [0, 160]); continue; }
    assert(of(180) >= 19, "the pause's: " + of(180));
    assert.eq(r.max, 180);
    assert.near(r.avg, (10 * 150 + 20 * 180 + 5 * 160) / 35, 2);
    // where it would have been: 9 s a shuttle
    s.forEach(x => assert.eq(x[4], Math.floor(x[0] / 9 + 1e-6), "shuttle at " + x[0]));
  }
});

test("pause: a long one's heart rate is thinned out, so that there's never much to keep", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  h.tx(`${BT}.start(20,{start:Date.now()})`);
  const f = h.eval(`${BT}.status().f`);
  await h.wait(3000);
  await h.gb({ t: "beeptest-pause", n: 1 });
  h.tx('Bangle.emit("HRM",{bpm:120,confidence:90})');
  await h.wait(300000);
  await h.gb({ t: "beeptest-resume", n: 1, d: 0 });
  await h.gb({ t: "beeptest-stop" });
  const s = readFile(h, f).split("\n").filter(l => /^\d+[.]\d,120/.test(l)).map(l => +l.split(",")[0]);
  assert(s.length > 60 && s.length < 125, "samples: " + s.length);
  assert(s.every((t, i) => !i || t - s[i - 1] < 6.1), "no hole: " + s);
  assert.eq(history(h)[0].avg, 120);
});

test("stop while paused: the last sample has the heart rate as of the pause, not of the stop (also after a load())", async h => {
  const lastSample = f => readFile(h, f).split("\n").filter(l => /^\d/.test(l)).pop().split(",");
  for (const reload of [false, true]) {
    await h.connect();
    await h.load("beeptest.app.js");
    startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
    const f = h.eval(`${BT}.status().f`);
    for (let i = 0; i < 3; i++) { h.tx('Bangle.emit("HRM",{bpm:171,confidence:95})'); await h.wait(1000); }
    const at = h.eval(`${BT}.status().t`);
    await h.gb({ t: "beeptest-pause", n: 1, at });
    if (reload) await h.load("beeptest.app.js");
    // standing still: the heart rate comes down while it's paused
    h.tx('Bangle.emit("HRM",{bpm:139,confidence:94})');
    await h.wait(3000);
    await h.gb({ t: "beeptest-stop" });
    const last = lastSample(f);
    assert.near(+last[0], at, 0.05, "as of the pause");
    assert.eq([last[1], last[2]], ["171", "95"], (reload ? "after a load(): " : "") + last.join());
  }
});

test("stop from the watch's menu: the last sample has the heart rate as of opening the menu", async h => {
  await h.load("beeptest.app.js");
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  const f = h.eval(`${BT}.status().f`);
  for (let i = 0; i < 3; i++) { h.tx('Bangle.emit("HRM",{bpm:168,confidence:97})'); await h.wait(1000); }
  spyMenu(h);
  h.tx("showMenu()");
  h.tx('Bangle.emit("HRM",{bpm:141,confidence:90})');
  await h.wait(2500);
  h.tx('MENU["Stop & save"]()');
  const lines = readFile(h, f).split("\n");
  const end = lines.find(l => /^end,/.test(l)).split(",");
  const last = lines.filter(l => /^\d/.test(l)).filter(l => +l.split(",")[0] <= +end[1]).pop().split(",");
  assert.eq(last[0], end[1], "the stop's own sample");
  assert.eq([last[1], last[2]], ["168", "97"], last.join());
});

test("pause: kept across a load(); the watch's menu goes on by itself, and live says so; forgotten for an hour, it's saved", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  const at = h.eval(`${BT}.status().t`);
  await h.gb({ t: "beeptest-pause", n: 1, at });
  await h.load("beeptest.app.js");
  let s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.paused], [3, 2, true]);
  await h.wait(30000);
  await h.gb({ t: "beeptest-live", on: true });
  spyMenu(h);
  h.tx("showMenu()");
  assert(menuItems(h).join().endsWith("Resume,Rejoin"), menuItems(h).join());
  h.tx("MENU.Resume()");
  assert.eq(psOf(h), "1:");
  assert.near(h.eval(`${BT}.status().t`), at, 0.2);
  await h.gb({ t: "beeptest-pause", n: 2 });
  // (an hour ago, less 5 s)
  h.tx(`(function(s){var j=s.readJSON("beeptest.state.json");j.start-=3595;s.writeJSON("beeptest.state.json",j);E.removeAllListeners("kill")})(require("Storage"))`);
  await h.load("beeptest.app.js");
  assert.eq(h.eval(`${BT}.status().paused`), true, "still paused");
  await h.wait(6000);
  assert(!h.eval(`${BT}.active()`));
  assert.eq([history(h)[0].l, history(h)[0].s], [3, 2]);
});

test("live: a load() ends it, and the phone's next beeptest-live starts it again", async h => {
  await h.connect();
  startAgo(h, 20, 30);
  await h.gb({ t: "beeptest-live", on: true });
  await h.load();
  let n = lives(h).length;
  await h.wait(3000);
  assert.eq(lives(h).length, n, "gone with the load");
  await h.gb({ t: "beeptest-live", on: true });
  await h.wait(3000);
  assert(lives(h).length >= n + 3, "back");
  assert.eq(h.eval('require("Storage").list(/^beeptest\\./).filter(function(f){return !/\\.csv|beeptest\\.(app\\.js|img|boot\\.js|wid\\.js|info|sync|state\\.json)$|^beeptest$/.test(f)})'), [], "nothing written for it");
});

test("live: the cues stay on time while it's sent, and none goes out just before a cue", async h => {
  h.tx(`global.TX=[];(function(o){Bluetooth.println=function(s){if(s&&s.indexOf('"live"')>0)TX.push(getTime());return o.apply(Bluetooth,arguments)}})(Bluetooth.println)`);
  await h.connect();
  spyBuzz(h);
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  const start = h.eval('require("Storage").readJSON("beeptest.state.json").start');
  for (let i = 0; i < 14; i++) {
    await h.gb({ t: "beeptest-live", on: true }); // every 5 s, as the phone does
    await h.wait(4950);
  }
  const buzz = h.eval("BUZZ").map(b => b[0] - start);
  const shuttles = h.eval("BUZZ").filter(b => b[1] == 300).map(b => b[0] - start);
  assert.eq(shuttles.length, 6);
  shuttles.forEach((t, i) => assert.near(t, 9 * (i + 1), 0.015, "shuttle " + (i + 1)));
  const sent = h.eval("TX").map(t => t - start);
  assert(sent.length > 60, "sent: " + sent.length);
  for (const t of sent) assert(!buzz.some(b => b - t > 0 && b - t < 0.05), `a live at ${t.toFixed(3)} just before a cue`);
});

// ---------- beeptest-start and beeptest-stop ----------

test("start: saves the settings, arms a test cd s ahead, answers live and state, opens the app", async h => {
  await h.connect();
  await h.load(); // the clock
  spyBuzz(h);
  await h.gb({ t: "beeptest-start", m: 18, p: [8.5, 0.25], gps: true, cd: 5 });
  assert.eq(settingsFile(h), { m: 18, cm: 18, gps: true, p: [8.5, 0.25], cp: [8.5, 0.25] });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p, st.gps], [18, [8.5, 0.25], true]);
  const got = ours(h);
  assert.eq(got.map(e => e.event).sort(), ["live", "state"]);
  assert.eq(got.find(e => e.event == "live"), { event: "live", st: "run", f: st.file, m: "18", p: "8.5+0.25", gps: "true", t: "-5.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert.eq(got.find(e => e.event == "state").run, st.file);
  for (let i = 0; i < 40 && h.eval("global.__FILE__") != "beeptest.app.js"; i++) await h.wait(50);
  assert.eq(h.eval("global.__FILE__"), "beeptest.app.js", "the app opened");
  assert.eq(h.eval("view"), "countdown");
  assert(h.eval(`${BT}.status().t`) < -4, "still counting down after the app opened");
  await h.wait(5000);
  assert.eq(h.eval("view"), "run");
  assert.eq(h.eval("HRM_USERS"), { beeptest: 1 });
});

test("set: cd (the countdown) 1 to 60 s, a bad one ignored; state says it, 3 unless set; a start's own cd isn't kept", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq(last(h).cd, "3", "3 unless set");
  await h.gb({ t: "beeptest-set", cd: 45 });
  assert.eq(settingsFile(h), { m: 20, cd: 45 });
  assert.eq(last(h).cd, "45");
  for (const cd of [0, 61, -1, 1.5, "3", null, true]) {
    await h.gb({ t: "beeptest-set", cd });
    assert.eq(settingsFile(h).cd, 45, "a bad cd is ignored: " + JSON.stringify(cd));
  }
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 7 });
  assert.near(+ours(h).filter(e => e.event == "live").pop().t, -7, 0.06);
  assert.eq(settingsFile(h).cd, 45);
});

test("start: cd 0 starts now; cd 10, 60; anything else is 3", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  for (const [cd, want] of [[0, 0], [10, -10], [60, -60], [61, -3], [-1, -3], [2.5, -3], ["3", -3], [null, -3], [undefined, -3]]) {
    const from = ours(h).length;
    await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd });
    const live = ours(h).slice(from).find(e => e.event == "live");
    assert.near(+live.t, want, 0.06, "cd " + JSON.stringify(cd));
    h.tx(`${BT}.cancel()`);
  }
});

test("start: with a test already going, nothing starts; live and state say what is", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  startAgo(h, 15, 30);
  const f = h.eval(`${BT}.status().f`);
  const from = ours(h).length;
  await h.gb({ t: "beeptest-start", m: 20, p: 1, gps: false, cd: 3 });
  const got = ours(h).slice(from);
  assert.eq(got.map(e => e.event).sort(), ["live", "state"]);
  assert.eq([got.find(e => e.event == "live").f, got.find(e => e.event == "live").m], [f, "15"]);
  assert.eq(got.find(e => e.event == "state").run, f);
  assert.near(h.eval(`${BT}.status().t`), 30.05, 0.1, "the same test");
  assert.eq(settingsFile(h), { m: 20, gps: false, p: 1 }, "the settings saved all the same");
  await h.wait(1100);
  assert(lives(h).length > got.filter(e => e.event == "live").length, "and live is on");
});

test("start: a bad course or speeds leaves the watch's own", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:15,p:2})');
  await h.gb({ t: "beeptest-start", m: 4, p: [99, 0], gps: "no", cd: 0 });
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().p,${BT}.status().gps]`), [15, 2, false]);
});

test("start: the app's start screen goes to the countdown, the menu too", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  spyDraw(h);
  await h.gb({ t: "beeptest-start", m: 18, p: 0, gps: false, cd: 3 });
  assert.eq(h.eval("view"), "countdown");
  assert(h.eval("DRAWN").includes("Get ready 18m"), "drawn: " + h.eval("DRAWN"));
  assert.eq(h.eval("global.__FILE__"), "beeptest.app.js");
  h.tx(`${BT}.cancel()`);
  await h.wait(50);
  assert.eq(h.eval("view"), "ready", "a cancel from elsewhere brings the start screen back");
  spyMenu(h);
  h.tx("showMenu()");
  await h.gb({ t: "beeptest-start", m: 20, p: 0, gps: false, cd: 3 });
  assert.eq(h.eval("view"), "countdown");
});

test("stop: stops and saves the test as the watch's Stop does; live idle saved; the result shown", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  const f = h.eval(`${BT}.status().f`);
  await h.gb({ t: "beeptest-stop" });
  assert(!h.eval(`${BT}.active()`));
  assert.eq([history(h)[0].f, history(h)[0].l, history(h)[0].s], [f, 3, 2]);
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "saved" });
  assert.eq(ours(h).filter(e => e.event == "state").pop().run, "");
  assert.eq(h.eval("view"), "result");
});

test("stop: in the countdown, or with cancel, it's cancelled; with no test, live idle", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  let f = h.eval(`${BT}.status().f`);
  await h.gb({ t: "beeptest-stop" });
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "cancelled" }, "in the countdown");
  assert.eq(history(h), null);
  assert.eq(h.eval("view"), "ready");
  startAgo(h, 20, 100);
  f = h.eval(`${BT}.status().f`);
  await h.gb({ t: "beeptest-stop", cancel: true });
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "cancelled" }, "cancel");
  assert.eq(history(h), null);
  assert.eq(h.eval(`require("Storage").list(/^beeptest\\.\\d+\\.csv/)`), []);
  const n = ours(h).length;
  await h.gb({ t: "beeptest-stop" });
  assert.eq(ours(h).slice(n), [IDLE], "no test");
  // cancel must be true to cancel
  startAgo(h, 20, 100);
  await h.gb({ t: "beeptest-stop", cancel: "yes" });
  assert.eq([lastLive(h).end, history(h).length], ["saved", 1]);
});

test("stop: from the phone while the test's menu is open shows the result", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  spyMenu(h);
  h.tx("showMenu()");
  assert.eq(h.eval("view"), "menu");
  await h.gb({ t: "beeptest-stop" });
  assert.eq(h.eval("view"), "result");
});

test("the watch's own start and cancel send live too, when it's on", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-live", on: true });
  h.tx("startCountdown()");
  await h.wait(50);
  assert.eq([lastLive(h).st, lastLive(h).t], ["run", "-3.00"]);
  const f = lastLive(h).f;
  h.tx(`${BT}.cancel()`);
  await h.wait(50);
  assert.eq(lastLive(h), { event: "live", st: "idle", f, end: "cancelled" });
});

test("a test counting down is running for the sync: get answers busy, state names it", async h => {
  threeResults(h);
  await h.connect();
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  const f = h.eval(`${BT}.status().f`);
  const from = ours(h).length;
  await h.gb({ t: "beeptest-get", f: A });
  await h.gb({ t: "beeptest-sync", del: [f] });
  assert.eq(ours(h).slice(from)[0], { event: "busy", f: A });
  assert.eq(last(h).run, f);
  assert(h.eval(`${BT}.active()`), "not deleted");
});

test("the App Loader's download page lists any course, and speeds that aren't the standard ones", async () => {
  const html = require("fs").readFileSync(require("path").join(__dirname, "..", "interface.html"), "utf8");
  const script = [...html.matchAll(/<script>([^]*?)<\/script>/g)].map(m => m[1]).join("\n");
  const el = { addEventListener() {}, innerHTML: "", checked: false };
  const page = { document: { getElementById: () => el }, confirm: () => true, Util: {}, Puck: {}, BeepLog: {} };
  const render = new Function(...Object.keys(page), script + "\nreturn render;")(...Object.values(page));
  const r = (f, m, p) => ({ f, t: 1781344800000, m, p, l: 3, s: 1, d: 500, dur: 200, max: 150, avg: 130 });
  const D2 = "beeptest.1781000000.csv";
  const E2 = "beeptest.1780000000.csv";
  const F2 = "beeptest.1779000000.csv";
  render([r(A, 18, [8.5, 0.25]), r(B, 15, 1), r(C, 20, 0), Object.assign(r(D2, 15, 3), { t: 1781000000000 }),
    Object.assign(r(E2, 20, 4), { t: 1780000000000 }), Object.assign(r(F2, 18, TABLES.T21), { t: 1779000000000 })],
    [A, B, C, D2, E2, F2], "");
  const rows = el.innerHTML.split("<tr>").slice(2);
  assert(rows[0].includes("<td>18 m<br><small>8.5 +0.25 km/h</small></td>"), rows[0]);
  assert(rows[1].includes("<td>15 m<br><small>8, 8.5 km/h</small></td>"), rows[1]);
  assert(rows[2].includes("<td>20 m</td>"), rows[2]);
  assert(rows[3].includes("<td>15 m<br><small>UK police test</small></td>"), rows[3]);
  assert(rows[4].includes("<td>20 m<br><small>8.5, 9 km/h</small></td>"), rows[4]);
  assert(rows[5].includes("<td>18 m<br><small>Custom table, 21 levels</small></td>"), rows[5]);
});

test("malformed live, start and stop lines are ignored field by field, and nothing throws", async h => {
  await h.connect();
  await h.load("beeptest.app.js");
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:15,p:2,gps:true})');
  for (const m of [
    { t: "beeptest-live", on: null }, { t: "beeptest-live", on: 1 }, { t: "beeptest-stop", cancel: null },
    { t: "beeptest-start", m: {}, p: "8.5+0.25", gps: 1, cd: {} }, { t: "beeptest-stop", cancel: [] },
    { t: "beeptest-start" }, { t: "beeptest-stop" }, { t: "beeptest-set", m: [], p: [[]], gps: null },
    { t: "beeptest-start", m: 1e300, p: [1e300, -1e300], cd: 1e300 }, { t: "beeptest-stop", cancel: true }
  ]) await h.gb(m);
  assert.eq(settingsFile(h), { m: 15, p: 2, gps: true });
  assert.eq(history(h), null, "the tests it started were in their countdowns: cancelled");
  assert.eq(h.errors, []);
});

test("live: a test armed and started at once sends one live for both", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  for (const ms of [0, 0.4, 1]) {
    const from = lives(h).length;
    h.tx(`${BT}.start(20,{start:Date.now()+${ms}})`);
    await h.wait(50);
    const got = lives(h).slice(from);
    assert.eq(got.length, 1, `${ms} ms ahead: ${JSON.stringify(got)}`);
    assert.eq(got[0].st, "run");
    h.tx(`${BT}.cancel()`);
  }
});

// ---------- custom tables ("t8.5x7;9x8", from 0.0.10) ----------

test("set: a custom table, kept as its string (and as cp); state says it, with table 1", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, table: 1 });
  await h.gb({ t: "beeptest-set", m: 18, gps: false, p: TABLES.T21 });
  assert.eq(settingsFile(h), { m: 18, cm: 18, gps: false, p: TABLES.T21, cp: TABLES.T21 });
  assert.eq([last(h).event, last(h).m, last(h).p, last(h).table], ["state", "18", TABLES.T21, "1"]);
  // any course keeps it; another speed setting leaves it as cp
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq([last(h).m, last(h).p], ["20", TABLES.T21]);
  await h.gb({ t: "beeptest-set", p: 4 });
  assert.eq(settingsFile(h), { m: 20, cm: 18, gps: false, p: 4, cp: TABLES.T21 });
  await h.gb({ t: "beeptest-set", p: TABLES.T1 });
  assert.eq(settingsFile(h), { m: 20, cm: 18, gps: false, p: TABLES.T1, cp: TABLES.T1 }, "one level, the newest table kept");
  // custom [start, inc] takes cp's place
  await h.gb({ t: "beeptest-set", p: [8.5, 0.25] });
  assert.eq(settingsFile(h), { m: 20, cm: 18, gps: false, p: [8.5, 0.25], cp: [8.5, 0.25] });
  assert.eq(h.errors, []);
});

test("set: alternating levels, kept as their string (and how they alternate as al); state says them once the phone knows them", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 18, p: "a3x40:8.5+0.25" });
  assert.eq(settingsFile(h), { m: 18, cm: 18, p: "a3x40:8.5+0.25", al: "3x40", cp: [8.5, 0.25] });
  assert.eq([last(h).event, last(h).p, last(h).alt], ["state", undefined, "1"], "not to a phone that hasn't said alt");
  await h.gb({ t: "beeptest-sync", police: 1, presets: 6, alt: 1 });
  assert.eq(last(h).p, "a3x40:8.5+0.25");
  // on a table, only to one that knows tables too
  await h.gb({ t: "beeptest-set", p: "a2x50:" + TABLES.T3 });
  assert.eq(last(h).p, undefined);
  await h.gb({ t: "beeptest-sync", table: 1 });
  assert.eq(last(h).p, "a2x50:" + TABLES.T3);
  // a step back of twice its level at most
  await h.gb({ t: "beeptest-set", p: "a2x200:0" });
  assert.eq([last(h).p, last(h).altmax], ["a2x200:0", "200"]);
  await h.gb({ t: "beeptest-set", p: "a2x201:0" });
  assert.eq(last(h).p, "a2x200:0");
  // the police test is on 15 m; another course on its own is the standard speeds, alternating still
  await h.gb({ t: "beeptest-set", p: "a2x50:3" });
  assert.eq([last(h).p, last(h).m], ["a2x50:3", "15"]);
  await h.gb({ t: "beeptest-set", m: 20 });
  assert.eq([last(h).p, last(h).m], ["a2x50:0", "20"]);
  // bad ones left alone, and off again (al stays for the menu)
  for (const p of ["a0x50:0", "a2x50:9", "a2x50:", "a21x50:0", "a2x50:t8.50x7", "a" + "2x50:".repeat(500)]) {
    await h.gb({ t: "beeptest-set", p });
    assert.eq(last(h).p, "a2x50:0", p.slice(0, 20));
  }
  await h.gb({ t: "beeptest-set", p: 0 });
  assert.eq([settingsFile(h).p, settingsFile(h).al], [0, "2x50"]);
  assert.eq(h.errors, []);
});

test("set: intervals, kept as iv with the speeds they took the place of as bp; state says them once the phone knows them", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-set", m: 18, p: [8.5, 0.25] });
  await h.gb({ t: "beeptest-set", p: "i4x480x180" });
  assert.eq(settingsFile(h), { m: 18, cm: 18, p: "i4x480x180", cp: [8.5, 0.25], bp: [8.5, 0.25], iv: "i4x480x180" });
  assert.eq([last(h).event, last(h).p, last(h).iv], ["state", undefined, "1"], "not to a phone that hasn't said iv");
  await h.gb({ t: "beeptest-sync", table: 1, iv: 1 });
  assert.eq(last(h).p, "i4x480x180");
  await h.gb({ t: "beeptest-set", p: "i5x480x180" });
  await h.gb({ t: "beeptest-set", p: "i5x480x1" });
  assert.eq([last(h).p, settingsFile(h).bp], ["i5x480x180", [8.5, 0.25]], "a bad one left alone");
  await h.gb({ t: "beeptest-set", p: 0 });
  assert.eq([settingsFile(h).p, settingsFile(h).iv], [0, "i5x480x180"]);
  assert.eq(h.errors, []);
});

test("edit: an intervals result has no score to edit", async h => {
  const e = { t: 1781344800000, m: 20, p: "i4x240x180", l: 4, s: 1, d: 0, dur: 1600, max: 180, avg: 160, f: "beeptest.1781344800.csv" };
  h.tx(`require("Storage").writeJSON("beeptest.json",[${JSON.stringify(e)}])`);
  await h.connect();
  await h.gb({ t: "beeptest-edit", f: e.f, l: 3, s: 1 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.json")'), [e]);
});

test("set: a bad table is ignored like any bad value, field by field", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", table: 1 });
  await h.gb({ t: "beeptest-set", m: 18, p: TABLES.T3 });
  for (const p of ["t" + new Array(22).fill("9x8").join(";"), "t2.99x7", "t8.5x0", "t8.5x100", "t8.5x7;", "t8.50x7",
    "t", "", "8.5x7", "T8.5x7", "t8.5x7 ", "t8.5x1.5", "t8.505x7", "t" + "9x8;".repeat(1000) + "9x8"]) {
    await h.gb({ t: "beeptest-set", p, gps: true, m: 19 });
    assert.eq(settingsFile(h), { m: 19, cm: 19, p: TABLES.T3, cp: TABLES.T3, gps: true }, JSON.stringify(p.slice(0, 30)));
    assert.eq([last(h).event, last(h).p, last(h).m], ["state", TABLES.T3, "19"]);
    await h.gb({ t: "beeptest-set", m: 18 });
  }
  assert.eq(h.errors, []);
});

/* A phone app from before tables (no table in its beeptest-sync) refuses
   a whole state with a p it doesn't know: the watch leaves a table out of
   state until a phone has said table 1, kept for good, as for p 3 and 4.
   live and the history carry it all the same (such a phone refuses those
   live events and skips those results, as for a preset it doesn't know). */
test("state: a table's p only once a phone has said table 1, kept across a load(); live and the history have it", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5 });
  await h.gb({ t: "beeptest-set", m: 20, p: TABLES.T3 });
  let s = last(h);
  assert.eq([s.event, s.m, "p" in s, s.table, s.live], ["state", "20", false, "1", "1"], JSON.stringify(s));
  assert.eq(settingsFile(h), { m: 20, p: TABLES.T3, cp: TABLES.T3 }, "the table all the same");
  // another p goes as ever
  await h.gb({ t: "beeptest-set", p: [8.5, 0.25] });
  assert.eq(last(h).p, "8.5+0.25");
  await h.gb({ t: "beeptest-set", p: TABLES.T3 });
  assert(!("p" in last(h)));
  // table that isn't 1 changes nothing
  for (const table of ["1", true, 2, null, [1]]) await h.gb({ t: "beeptest-sync", table });
  assert(!("p" in last(h)));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5 });
  // a test on it: live carries it (as for p 4 to a phone without it), and the history
  await h.gb({ t: "beeptest-live", on: true });
  await h.gb({ t: "beeptest-start", m: 20, p: TABLES.T3, gps: false, cd: 0 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq(lives(h).pop(), { event: "live", st: "run", f: st.file, m: "20", p: TABLES.T3, gps: "false", t: "0.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  s = ours(h).filter(e => e.event == "state").pop();
  assert.eq([s.run, "p" in s], [st.file, false]);
  await h.wait(9000);
  await h.gb({ t: "beeptest-stop" });
  assert.eq([history(h)[0].p, history(h)[0].l, history(h)[0].s], [TABLES.T3, 1, 1]);
  // this phone: the table from now on, kept for good
  threeResults(h);
  h.tx(`require("beeptest.sync").deleted(${JSON.stringify(C)})`);
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1, n: "3" });
  assert.eq([last(h).n, last(h).p, last(h).table], ["3", TABLES.T3, "1"]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, del: [C], table: 1 });
  await h.load();
  await h.gb({ t: "beeptest-sync" });
  assert.eq(last(h).p, TABLES.T3, "after a load(), and a sync without it");
  assert.eq(h.errors, []);
});

test("start: a table from the phone runs on it to its end after the last level, live saying so", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1 });
  await h.load("beeptest.app.js");
  spyBuzz(h);
  await h.gb({ t: "beeptest-live", on: true });
  const t0 = h.eval("getTime()");
  await h.gb({ t: "beeptest-start", m: 10, p: TABLES.SHORT, gps: false, cd: 3 });
  assert.eq(settingsFile(h), { m: 10, cm: 10, gps: false, p: TABLES.SHORT, cp: TABLES.SHORT });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [10, TABLES.SHORT]);
  assert.eq(lives(h).pop(), { event: "live", st: "run", f: st.file, m: "10", p: TABLES.SHORT, gps: "false", t: "-3.00", bpm: "0", gs: "", miss: "2", late: "", tm: "", ps: "", mt: "", mw: "" });
  assert.eq(readFile(h, st.file).split("\n")[0].split(",").slice(3), ["10", TABLES.SHORT], "the start line");
  for (let i = 0; i < 4; i++) { await h.wait(4000); await h.gb({ t: "beeptest-live", on: true }); }
  assert(!h.eval(`${BT}.active()`), "ended after level 3, 12.5 s in");
  const l = lives(h);
  assert.eq(l.filter(e => e.st == "idle"), [{ event: "live", st: "idle", f: "", end: "" }, { event: "live", st: "idle", f: st.file, end: "saved" },
    { event: "live", st: "idle", f: "", end: "" }], "the page opening, the test saved, then the page's repeat");
  assert(l.filter(e => e.st == "run" && e.f == st.file).length >= 15, "every second");
  assert.eq([history(h)[0].p, history(h)[0].l, history(h)[0].s, history(h)[0].d], [TABLES.SHORT, 3, 2, 50]);
  assert.eq(h.eval("view"), "result");
  // the cues on time (the level's at 0, 6 and 8.5 s), live or not
  const level = h.eval("BUZZ").filter(b => b[1] == 250).map(b => b[0] - t0 - 3);
  assert.eq(level.length, 9);
  [0, 6, 8.5].forEach((x, i) => assert.near(level[i * 3], x, 0.06, "level " + (i + 1)));
  assert.eq(h.errors, []);
});

test("a test in progress keeps its own table when the settings change, on the phone or the watch", async h => {
  await h.connect();
  await h.gb({ t: "beeptest-sync", table: 1 });
  await h.load("beeptest.app.js");
  await h.gb({ t: "beeptest-set", m: 18, p: TABLES.T21 });
  startAgo(h, 18, timeAt(h, 18, 4, 5, JSON.stringify(TABLES.T21)) + 1, { p: JSON.stringify(TABLES.T21) });
  const before = h.eval(`${BT}.status()`);
  assert.eq([before.level, before.shuttle, before.shuttles, before.speed], [4, 5, 12, 9.7]);
  // another table, then custom speeds and a course, from the phone mid-test
  await h.gb({ t: "beeptest-set", m: 20, p: TABLES.T3 });
  await h.wait(1000);
  let s = h.eval(`${BT}.status()`);
  assert.eq([s.m, s.p, s.level, s.shuttles, s.speed], [18, TABLES.T21, 4, 12, 9.7]);
  assert.eq(last(h).p, TABLES.T3, "the settings are the new table");
  await h.gb({ t: "beeptest-set", m: 15, p: [8, 1] });
  // and asking the engine about other tables in between doesn't move it
  h.eval(`${BT}.shuttles(20,${JSON.stringify(TABLES.T3)})`);
  h.eval(`${BT}.position(15,100,[8,1])`);
  await h.wait(1000);
  s = h.eval(`${BT}.status()`);
  assert.eq([s.m, s.p, s.level, s.shuttles, s.speed], [18, TABLES.T21, 4, 12, 9.7]);
  assert(s.t - before.t >= 2 && s.t - before.t < 2.5, "the time went on: " + (s.t - before.t));
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.p, res.l], [18, TABLES.T21, 4]);
  assert.eq(h.errors, []);
});

// ---------- edited scores (beeptest-edit, from 0.0.11) ----------

/* A history entry, no log needed: an edit only reads and writes the
   history */
const entry = (t, m, l, s, d, p) => Object.assign({ t: t * 1000, m, l, s, d, dur: 300, max: 139, avg: 120 },
  p === undefined ? {} : { p }, { f: "beeptest." + t + ".csv" });
const setHistory = (h, hist) => h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(hist)})`);

test("edit: the score goes on the history entry as el, es and ed beside the recorded one; no answer", async h => {
  const hist = threeResults(h);
  await h.connect();
  h.tx('global.EDITS=[];Bangle.on("beeptest",function(e){if(e.type=="edit")EDITS.push(e.data.f)})');
  await h.gb({ t: "beeptest-sync" });
  const before = ours(h).length, hist0 = last(h).hist;
  assert.eq([hist[0].l, hist[0].s, hist[0].d], [7, 3, 1080], "recorded 7.3, 54 shuttles");
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  assert.eq(history(h)[0], Object.assign({}, hist[0], { el: 5, es: 2, ed: 680 }), "5.2: 34 shuttles of 20 m");
  assert.eq(history(h).slice(1), hist.slice(1), "the others as they were");
  assert.eq(ours(h).length, before, "no answer");
  assert.eq(h.eval("EDITS"), [A], "a beeptest edit event");
  // the next sync's state says the new history; get sends it with the edit
  await h.gb({ t: "beeptest-sync", n: "7" });
  const text = histJSON(h);
  assert.eq([last(h).n, last(h).hist], ["7", text.length + ":" + crc(text)]);
  assert(last(h).hist != hist0, "the history changed");
  assert(text.includes('"f":"' + A + '","el":5,"es":2,"ed":680}'), text);
  await h.gb({ t: "beeptest-get", f: "beeptest.json" });
  assert.eq(joined(await untilEnd(h, "beeptest.json", before)), text, "the history the phone gets has it");
  // up a level, then the same again: written once
  await h.gb({ t: "beeptest-edit", f: A, l: 8, s: 1 });
  assert.eq([history(h)[0].el, history(h)[0].es, history(h)[0].ed, history(h)[0].l, history(h)[0].s, history(h)[0].d],
    [8, 1, 1240, 7, 3, 1080]);
  await h.gb({ t: "beeptest-edit", f: A, l: 8, s: 1 });
  assert.eq(h.eval("EDITS").length, 2, "the same edit again writes nothing");
  // without l and s it's taken off, and so it is with the recorded score
  await h.gb({ t: "beeptest-edit", f: A });
  assert.eq(history(h)[0], hist[0]);
  await h.gb({ t: "beeptest-edit", f: A });
  assert.eq(h.eval("EDITS").length, 3, "nothing to take off: no write");
  await h.gb({ t: "beeptest-edit", f: B, l: 1, s: 1 });
  assert.eq([history(h)[1].el, history(h)[1].es, history(h)[1].ed], [1, 1, 15], "15 m: one shuttle");
  await h.gb({ t: "beeptest-edit", f: B, l: hist[1].l, s: hist[1].s });
  assert.eq(history(h), hist, "the recorded score: no edit");
  // 0.0, the lowest, is a score too
  await h.gb({ t: "beeptest-edit", f: C, l: 0, s: 0 });
  assert.eq([history(h)[2].el, history(h)[2].es, history(h)[2].ed], [0, 0, 0]);
  assert.eq(ours(h).length, before + ours(h).slice(before).filter(e => e.f == "beeptest.json").length + 1,
    "only the asked for state and the history were sent");
  assert.eq(h.errors, []);
});

test("edit: a result the history hasn't got, or not a log's name, is ignored", async h => {
  const hist = threeResults(h);
  await h.connect();
  for (const f of ["beeptest.1700000000.csv", "beeptest.json", "beeptest.1781344800.csv ", "", null, 1781344800, [A], { f: A }])
    await h.gb({ t: "beeptest-edit", f, l: 5, s: 2 });
  await h.gb({ t: "beeptest-edit", l: 5, s: 2 });
  assert.eq(history(h), hist);
  // with no history at all
  h.tx('require("Storage").erase("beeptest.json")');
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  assert.eq(history(h), null, "no history written");
  h.tx('require("Storage").write("beeptest.json","{}")');
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  assert.eq(h.eval('require("Storage").read("beeptest.json")'), "{}", "not a list: left as it is");
  assert.eq(h.errors, []);
});

test("edit: a score the result's own test can't have is refused, one by one", async h => {
  const std = entry(1781344800, 20, 7, 3, 1080), police = entry(1781258400, 20, 9, 2, 1395, 3),
    table = entry(1781172000, 10, 2, 1, 30, TABLES.SHORT), custom = entry(1781085600, 18, 4, 1, 0, [8.5, 0.25]),
    p4 = entry(1781000000, 15, 3, 2, 0, 4), alt = entry(1780900000, 20, 5, 0, 880, "a2x50:0");
  const hist = [std, police, table, custom, p4, alt];
  setHistory(h, hist);
  await h.connect();
  const shuttles = (m, p) => h.eval(`${BT}.shuttles(${m},${JSON.stringify(p)})`);
  const cases = [
    // [entry, refused, taken: [l, s, ed]]
    [std, [[21, 17], [22, 1], [7, 0], [0, 1], [1, 0], [-1, 1], [7.5, 2], [7, 2.5], ["7", 2], [7, "2"], [7, null], [null, null],
      [NaN, 1], [Infinity, 1], [1e300, 1], [[7], 2]], [[21, 16, 20 * shuttles(20, 0).reduce((a, b) => a + b)], [1, 1, 20], [0, 0, 0]]],
    // the police test: its own table, on 15 m whatever m says
    [police, [[17, 15], [18, 1], [21, 1]], [[17, 14, 2670], [1, 1, 15], [5, 4, 15 * (shuttles(15, 3).slice(0, 4).reduce((a, b) => a + b) + 4)]]],
    // a custom table: level 2 is one shuttle, level 3 the last
    [table, [[2, 2], [4, 1], [3, 3], [1, 3]], [[3, 2, 50], [3, 1, 40], [1, 2, 20]]],
    // custom speeds and 8.5, 9.0, 9.5... (p 4): their own shuttles
    [custom, [[1, shuttles(18, [8.5, 0.25])[0] + 1]], [[1, shuttles(18, [8.5, 0.25])[0], 18 * shuttles(18, [8.5, 0.25])[0]]]],
    // alternating levels: scored as its speeds, but the steps back between
    // are run too (5.2: 7+8+4+8+4+9+4+2 on 20 m; 2.8, sent for 3.0, is after level 2's 4)
    [alt, [[21, 17], [7, 0], [5, 10]], [[5, 2, 20 * 46], [2, 3, 200], [2, 8, 380], [4, 9, 880], [21, 16, 20 * 356]]],
    [p4, [[1, shuttles(15, 4)[0] + 1]], [[1, shuttles(15, 4)[0], 15 * shuttles(15, 4)[0]]]]
  ];
  for (const [e, refused, taken] of cases) {
    const i = hist.indexOf(e);
    for (const [l, s] of refused) {
      await h.gb({ t: "beeptest-edit", f: e.f, l, s });
      assert.eq(history(h)[i], e, `${e.f} ${JSON.stringify([l, s])} refused`);
    }
    // only one of l and s
    await h.gb({ t: "beeptest-edit", f: e.f, l: 1 });
    await h.gb({ t: "beeptest-edit", f: e.f, s: 1 });
    assert.eq(history(h)[i], e, `${e.f}: l or s alone refused`);
    for (const [l, s, ed] of taken) {
      await h.gb({ t: "beeptest-edit", f: e.f, l, s });
      const got = history(h)[i];
      assert.eq([got.el, got.es, got.ed, got.l, got.s, got.d], [l, s, ed, e.l, e.s, e.d], `${e.f} ${l}.${s}`);
    }
    await h.gb({ t: "beeptest-edit", f: e.f });
  }
  assert.eq(history(h), hist, "all taken off again");
  assert.eq(h.errors, []);
});

test("edit: taken while a test runs, its cues on time; the running test's own result isn't in the history", async h => {
  const hist = threeResults(h);
  await h.connect();
  spyBuzz(h);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(20)`);
  const run = h.eval(`require("Storage").readJSON("beeptest.state.json").file`);
  await h.wait(4000);
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  await h.gb({ t: "beeptest-edit", f: run, l: 1, s: 1 });
  await h.gb({ t: "beeptest-sync", edit: 1, n: "5" });
  assert.eq([last(h).run, last(h).n], [run, "5"]);
  assert.eq([history(h)[0].el, history(h)[0].es, history(h)[0].ed], [5, 2, 680]);
  assert.eq(history(h).length, hist.length, "the running test isn't a result yet");
  await h.wait(26000);
  const buzz = h.eval("BUZZ").map(b => +(b[0] - t0).toFixed(2));
  assert.eq(buzz.filter(t => t > 1).slice(0, 3), [9, 18, 27], "shuttle cues at 9, 18, 27 s: " + buzz);
  const res = h.eval(`${BT}.stop(false)`);
  assert(res.el === undefined, "its result has no edit");
  assert.eq([history(h)[0].f, history(h)[1].el], [run, 5], "the edit kept when the test's result goes in");
  assert.eq(h.errors, []);
});

test("edit: taken while a table test runs, for results on another course and table, keeps the running test's table", async h => {
  const { T3, T21 } = TABLES;
  const hist = threeResults(h);
  Object.assign(hist[1], { m: 18, p: T3 });
  h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(hist)})`);
  await h.connect();
  spyBuzz(h);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(20,{p:${JSON.stringify(T21)}})`);
  await h.wait(4000);
  const kept = h.eval(`${BT}.kept()`);
  assert.eq(kept, ["20/" + T21, T21], "the running test's table kept");
  // B, 18 m on T3: level 2's 3rd shuttle is 7 + 3 shuttles, 180 m; A, the
  // standard test on 20 m: 7 + 8 + 8 + 9 + 2 = 34 shuttles, 680 m
  await h.gb({ t: "beeptest-edit", f: B, l: 2, s: 3 });
  assert.eq(h.eval(`${BT}.kept()`), kept, "still the running test's, after an edit on a table");
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  assert.eq(h.eval(`${BT}.kept()`), kept, "still the running test's, after an edit on the standard test");
  // a score T3 hasn't got is refused, as ever
  await h.gb({ t: "beeptest-edit", f: B, l: 4, s: 1 });
  assert.eq([history(h)[1].el, history(h)[1].es, history(h)[1].ed], [2, 3, 180]);
  assert.eq([history(h)[0].el, history(h)[0].es, history(h)[0].ed], [5, 2, 680]);
  await h.wait(24000);
  const each = 20 * 3.6 / 8.05;
  const buzz = h.eval("BUZZ").map(b => +(b[0] - t0).toFixed(2));
  const cues = buzz.filter(t => t > 1).slice(0, 3);
  assert(cues.length == 3 && cues.every((t, i) => Math.abs(t - (i + 1) * each) < 0.03),
    "shuttle cues every " + each.toFixed(2) + " s, T21's 8.05 km/h: " + buzz);
  assert.eq(h.eval(`${BT}.kept()`), kept);
  assert.eq(h.errors, []);
});

test("sync: edit 1 kept in beeptest.sync.json for good; a phone without it syncs as ever", async h => {
  const hist = threeResults(h);
  await h.connect();
  // a phone from before edits: no edit in its sync, the same state, deletes done
  await h.gb({ t: "beeptest-sync", police: 1, presets: 5, table: 1, del: [C], n: "1" });
  assert.eq([last(h).n, last(h).edit], ["1", "1"]);
  assert.eq(history(h).map(r => r.f), [A, B]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, table: 1 });
  for (const edit of ["1", true, 2, null, [1], 0]) await h.gb({ t: "beeptest-sync", edit });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, table: 1 });
  await h.gb({ t: "beeptest-sync", edit: 1 });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, table: 1, edit: 1 });
  await h.load();
  await h.gb({ t: "beeptest-sync" });
  assert.eq(h.eval('require("Storage").readJSON("beeptest.sync.json")'), { police: 1, presets: 5, table: 1, edit: 1 },
    "kept across a load(), and a sync without it");
  // and an edit made then leaves the recorded fields as an older phone reads them
  await h.gb({ t: "beeptest-edit", f: A, l: 5, s: 2 });
  const a = history(h)[0];
  assert.eq([a.t, a.m, a.l, a.s, a.d, a.dur, a.max, a.avg, a.f], [hist[0].t, 20, 7, 3, 1080, 400, 139, 120, A]);
  assert.eq(h.errors, []);
});
