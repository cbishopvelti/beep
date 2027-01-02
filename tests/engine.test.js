/* The test engine (lib.js, module "beeptest"): timings, cues, results,
   resuming after an app change, cancel, HR and GPS logging.
   Run: node tests/run.js tests/engine.test.js -v */
const { test, assert } = require("./harness");
const { BT, timeAt, startAgo, spyBuzz, readFile, TABLES, levelsOf } = require("./helpers");
const BeepLog = require("../beeplog.js");

const hist = h => h.eval('require("Storage").readJSON("beeptest.json",1)||[]');

test("tables: 8.0 then 9.0 km/h, +0.5 a level, about a minute each", async h => {
  assert.eq(h.eval(`[${BT}.speed(1),${BT}.speed(2),${BT}.speed(3),${BT}.speed(21)]`), [8, 9, 9.5, 18.5]);
  assert.eq(h.eval(`${BT}.TESTS[20]`), [7, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16, 16]);
  assert.eq(h.eval(`${BT}.TESTS[15]`), [9, 10, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21]);
  assert.eq(h.eval(`[${BT}.shuttleTime(20,1),${BT}.shuttleTime(15,1)]`), [9, 6.75]);
  for (const m of [20, 15])
    for (let l = 1; l <= 21; l++) {
      const d = timeAt(h, m, l + 1, 0) - timeAt(h, m, l, 0);
      assert(d > 58 && d < 66.5, `${m}m level ${l} lasts ${d}s`);
    }
});

test("incline (treadmill mode): the slope whose climb over a shuttle takes the kinetic energy a turn restarts, v^2 / (2 g L); twice that counting braking; the air's drag as a slope for the body weight; or a fixed one", async h => {
  // worked out here: sin a = v^2 / (2 g L), the grade 100 tan a (braking: v^2 / (g L);
  // air: + 100 x 1/2 rho CdA v^2 / (kg g), rho 1.225, CdA 0.4, 70 kg unless the setting says)
  const air = (v, kg) => 100 * 0.5 * 1.225 * 0.4 * v * v / ((kg || 70) * 9.80665);
  const grade = (kmh, L, f) => { const v = kmh / 3.6, x = v * v / (2 * 9.80665 * L) * (f & 2 ? 2 : 1); return 100 * x / Math.sqrt(1 - x * x) + (f & 4 ? air(v, Math.floor(f / 2048)) : 0); };
  const inc = (m, l, p, f) => h.eval(`${BT}.incline(${m},${l},${JSON.stringify(p)},${f || 0})`);
  for (const f of [1, 3, 5, 7, 7 + 2048 * 55, 5 + 2048 * 120])
    assert.near(inc(20, 3, 0, f), grade(9.5, 20, f), 1e-9, "options " + f);
  assert.eq([1, 3, 5, 7].map(f => inc(20, 1, 0, f).toFixed(1)), ["1.3", "2.5", "1.4", "2.7"]);
  assert.eq([5, 7, 7 + 2048 * 55, 7 + 2048 * 90].map(f => inc(20, 21, 0, f).toFixed(1)), ["7.7", "14.5", "14.8", "14.3"]);
  // a fixed incline (8 x (1 + tenths of a percent)): that at every level, whatever the options
  assert.eq([1, 21].map(l => inc(20, l, 0, 7 + 8 * 26).toFixed(1)), ["2.5", "2.5"]);
  assert.eq(inc(20, 9, 0, 1 + 8).toFixed(1), "0.0");
  assert.eq(h.eval(`[${BT}.tmFixed(7), ${BT}.tmFixed(7 + 8 * 26), ${BT}.tmKg(7), ${BT}.tmKg(7 + 2048 * 82)]`), [null, 25, 70, 82]);
  for (const [m, l, p, kmh] of [[20, 1, 0, 8], [20, 2, 0, 9], [20, 21, 0, 18.5], [15, 1, 0, 8], [18, 3, 4, 9.5], [20, 2, [10, 1], 11]])
    assert.near(inc(m, l, p), grade(kmh, m), 1e-9, `${m}m level ${l} of ${JSON.stringify(p)}`);
  // the police test: its table's seconds a shuttle, always on 15m
  assert.near(inc(20, 5, 3), grade(15 * 3.6 / 5.47, 15), 1e-9);
  // a custom table's own speeds
  assert.near(inc(20, 2, "t8.5x7;9x8"), grade(9, 20), 1e-9);
  // the screens' one decimal: 1.3% at the standard test's start, 6.7% at its end
  assert.eq([inc(20, 1, 0).toFixed(1), inc(20, 21, 0).toFixed(1), inc(15, 21, 0).toFixed(1)], ["1.3", "6.7", "9.0"]);
  // the setting: options, a fixed incline to 15% and a weight of 30 to 200 kg; true is on with
  // braking and air, anything else 6 (off, with them)
  assert.eq(h.eval(`[0,1,7,true,8,7+8*151,7+8*152,7+2048*30,7+2048*200,7+2048*29,7+2048*201,-1,1.5,"1",undefined].map(${BT}.tmSet)`),
    [0, 1, 7, 7, 8, 1215, 6, 61447, 409607, 6, 6, 6, 6, 6, 6]);
  // with the shuttle buzz off (2^19), the weight below it still read
  const Q = 524288;
  assert.eq(h.eval(`[${Q + 7},${Q + 7 + 2048 * 80},${Q + 7 + 2048 * 29},${21 * 2 * Q + 5}].map(${BT}.tmSet)`), [Q + 7, Q + 7 + 2048 * 80, 6, 6]);
  assert.eq(h.eval(`[${BT}.tmKg(${Q + 7 + 2048 * 80}), ${BT}.tmKg(${Q + 7})]`), [80, 70]);
  assert.near(inc(20, 21, 0, Q + 7 + 2048 * 80), inc(20, 21, 0, 7 + 2048 * 80), 1e-12, "the bit leaves the incline as it is");
  // a share of the braking (2^20 x 5% steps, with TM_BRAKE): 1 + share times the restart's
  const B = 1048576;
  const share = (kmh, L, s) => { const v = kmh / 3.6, x = v * v / (2 * 9.80665 * L) * (1 + s); return 100 * x / Math.sqrt(1 - x * x); };
  assert.near(inc(20, 10, 0, 3 + 10 * B), share(13, 20, 0.5), 1e-9, "half");
  assert.near(inc(20, 10, 0, 3 + 19 * B), share(13, 20, 0.95), 1e-9, "95%");
  assert.near(inc(20, 10, 0, 3), share(13, 20, 1), 1e-9, "all, as ever");
  assert.eq(h.eval(`[3 + 10 * ${B}, 3, 1, 1 + 10 * ${B}].map(${BT}.tmBrake)`), [50, 100, 0, 0]);
  assert.eq(h.eval(`[${3 + 10 * B}, ${3 + 19 * B + Q}, ${3 + 20 * B}, ${1 + 10 * B}].map(${BT}.tmSet)`), [3 + 10 * B, 3 + 19 * B + Q, 6, 1 + 10 * B]);
});

test("other speed progressions: 8.0, 8.5, 9.0... and 8.5, 9.5, 10.0..., levels over a minute", async h => {
  const sp = p => h.eval(`[1,2,3,21].map(function(l){return ${BT}.speed(l,${p})})`);
  assert.eq(sp(1), [8, 8.5, 9, 18]);
  assert.eq(sp(2), [8.5, 9.5, 10, 19]);
  assert.eq(h.eval(`${BT}.shuttles(20,0)`), h.eval(`${BT}.TESTS[20]`), "standard table kept");
  for (const p of [1, 2])
    for (const m of [20, 15]) {
      assert.eq(h.eval(`${BT}.shuttles(${m},${p}).length`), 21);
      for (let l = 1; l <= 21; l++) {
        const d = timeAt(h, m, l + 1, 0, p) - timeAt(h, m, l, 0, p);
        assert(d > 60 && d < 68, `${m}m progression ${p} level ${l} lasts ${d}s`);
      }
    }
});

test("a test keeps its progression: status, resume and the saved result", async h => {
  startAgo(h, 20, timeAt(h, 20, 3, 2, 1) + 1, { p: 1 });
  let s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.p, s.speed], [3, 2, 1, 9]);
  await h.load(); // the clock: the boot file resumes it
  s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.p], [3, 2, 1]);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.p, res.l, res.s], [1, 3, 2]);
});

test("start: state saved, HR log started, HRM on, 3 buzzes", async h => {
  spyBuzz(h);
  h.tx(`${BT}.start(20)`);
  await h.wait(1000);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json",1)');
  assert.eq(st.m, 20);
  assert(/^beeptest\.\d+\.csv$/.test(st.file), st.file);
  assert.eq(h.eval("HRM_USERS"), { beeptest: 1 });
  assert.eq(h.eval("GPS_USERS"), {}, "no GPS unless asked");
  assert.eq(h.eval("BUZZ.length"), 3);
  const log = readFile(h, st.file).split("\n");
  assert(/^start,\d+,-?\d+,20,0$/.test(log[0]), log[0]);
  assert(log.length >= 3, "samples once a second");
});

test("cues: 1 buzz a shuttle, 3 at a new level, on the table's times", async h => {
  h.tx(`${BT}.start(20)`);
  spyBuzz(h);
  const t0 = h.eval(`getTime()`);
  await h.wait(64000);
  const buzz = h.eval("BUZZ").map(([t, l]) => [Math.round((t - t0) * 100) / 100, l]);
  // 6 shuttles at 9 s, then 3 buzzes when level 2 starts at 63 s
  const shuttles = buzz.filter(b => b[1] == 300).map(b => b[0]);
  assert.eq(shuttles.length, 6, JSON.stringify(buzz));
  shuttles.forEach((t, i) => assert.near(t, 9 * (i + 1), 0.05, `shuttle ${i + 1}`));
  const level = buzz.filter(b => b[1] == 250 && b[0] > 1); // not the start's
  assert.eq(level.length, 3, "three buzzes for level 2");
  assert.near(level[0][0], 63, 0.05, "level 2 at 63 s");
  assert.eq(h.eval(`${BT}.status().level`), 2);
});

test("cues on a treadmill with the shuttle buzz off (TM_QUIET): only each level's", async h => {
  h.tx(`${BT}.start(20,{tm:${1 + 524288}})`);
  spyBuzz(h);
  const t0 = h.eval(`getTime()`);
  await h.wait(64000);
  const buzz = h.eval("BUZZ").map(([t, l]) => [Math.round((t - t0) * 100) / 100, l]);
  assert.eq(buzz.filter(b => b[1] == 300).length, 0, JSON.stringify(buzz));
  assert.eq(buzz.filter(b => b[1] == 250 && b[0] > 1).length, 3, "three buzzes for level 2");
  h.tx(`${BT}.cancel()`);
});

test("stop: result is the last completed shuttle, saved with HR stats", async h => {
  startAgo(h, 20, timeAt(h, 20, 8, 5) + 2); // 2 s into shuttle 6 of level 8
  for (const bpm of [150, 160, 170]) { h.tx(`Bangle.emit("HRM",{bpm:${bpm},confidence:90})`); await h.wait(1000); }
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.l, res.s, res.d], [20, 8, 5, (7 + 8 + 8 + 9 + 9 + 10 + 10 + 5) * 20]);
  assert.eq([res.avg, res.max], [160, 170]);
  assert(!("vo2" in res), "no VO2max");
  assert.eq(hist(h)[0].f, res.f);
  assert.eq(h.eval('require("Storage").read("beeptest.state.json")===undefined'), true);
  assert.eq(h.eval("HRM_USERS"), {}, "HRM off");
  assert(/\nend,[\d.]+,8,5,1320,170,160\n$/.test(readFile(h, res.f)), "log ends with the result");
});

test("stop: the logs of results gone from the history (past the last 30) are kept, the newest 10 of them", async h => {
  // 3 results' logs in the history, and 15 older ones that aren't
  const names = [];
  for (let i = 0; i < 18; i++) {
    const f = `beeptest.${1700000000 + i * 1000}.csv`;
    names.push(f);
    h.tx(`require("Storage").open(${JSON.stringify(f)},"w").write("start\\n")`);
  }
  h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(names.slice(15).reverse().map((f, i) => ({ t: i, m: 20, p: 0, l: 1, s: 1, d: 20, dur: 9, max: 0, avg: 0, f })))})`);
  startAgo(h, 20, 20);
  const res = h.eval(`${BT}.stop(false)`);
  const left = h.eval('require("Storage").list(/^beeptest\\.\\d+\\.csv\\x01$/).map(function(n){return n.slice(0,-1)})').sort();
  assert.eq(left, names.slice(5).concat([res.f]).sort(), "the 5 oldest not in the history erased");
  assert.eq(hist(h).length, 4);
});

test("stop at a given time (when the button was pressed)", async h => {
  startAgo(h, 15, timeAt(h, 15, 3, 2) + 1);
  const at = h.eval(`${BT}.status().t`);
  await h.wait(30000); // the runner takes a while to choose Stop
  const res = h.eval(`${BT}.stop(false,${at})`);
  assert.eq([res.m, res.l, res.s, res.d], [15, 3, 2, (9 + 10 + 2) * 15]);
});

test("no shuttle completed: result 0.0; level done: the next level reached, 2.0 not 1.7", async h => {
  h.tx(`${BT}.start(20)`);
  await h.wait(3000);
  assert.eq(h.eval(`(function(r){return [r.l,r.s]})(${BT}.stop(false))`), [0, 0]);
  startAgo(h, 20, timeAt(h, 20, 2, 0) + 1);
  assert.eq(h.eval(`(function(r){return [r.l,r.s]})(${BT}.stop(false))`), [2, 0]);
});

test("score: a level's last shuttle is the next level's 0, for older results and edits", async h => {
  assert.eq(h.eval(`[${BT}.score(20, 0, 1, 7), ${BT}.score(20, 0, 1, 6), ${BT}.score(20, 0, 2, 0), ${BT}.score(20, 0, 21, 16), ${BT}.score(20, 0, 0, 0), ${BT}.score(undefined, undefined, 7, 10)]`),
    ["2.0", "1.6", "2.0", "21.16", "0.0", "8.0"]);
  assert.eq(h.eval(`[${BT}.score(18, 3, 2, 8), ${BT}.score(10, "t8.5x7;9x8", 1, 7), ${BT}.score(10, "t8.5x7;9x8", 2, 8)]`),
    ["3.0", "2.0", "2.8"]);
});

test("finishing level 21 ends the test with 21.16", async h => {
  startAgo(h, 20, timeAt(h, 20, 22, 0) - 3);
  await h.wait(4000);
  assert(!h.eval(`${BT}.active()`), "ended");
  assert.eq([hist(h)[0].l, hist(h)[0].s], [21, 16]);
});

test("keeps running after load(): cues, HR stats and log carry on", async h => {
  h.tx(`${BT}.start(20)`);
  h.tx(`Bangle.emit("HRM",{bpm:120,confidence:90})`);
  await h.wait(20500);
  await h.load(); // the clock, as after a long press
  assert(h.eval(`global.beepTest&&beepTest.active()`), "resumed by the boot file");
  assert.eq(h.eval("HRM_USERS"), { beeptest: 1 });
  assert(!/native/.test(h.eval("setTime.toString()")), "watching setTime again");
  spyBuzz(h);
  h.tx(`Bangle.emit("HRM",{bpm:140,confidence:90})`);
  await h.wait(20000);
  assert(h.eval("BUZZ.length") >= 2, "cues at the clock");
  await h.load("beeptest.app.js");
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq(res.max, 140);
  assert(res.avg > 120 && res.avg < 140, "HR stats from before and after: " + res.avg);
  const lines = readFile(h, res.f).split("\n").filter(l => /^\d/.test(l));
  assert(lines.length >= 38 && lines.length <= 46, "a sample a second: " + lines.length);
  const ts = lines.map(l => +l.split(",")[0]);
  for (let i = 1; i < ts.length; i++) assert(ts[i] >= ts[i - 1], "in time order");
});

/* Pretend the watch was off (or crashed) for `secs`: no "kill" saved the
   state, and the saved start moves back so that much time has passed */
function switchedOff(h, secs) {
  h.tx(`E.removeAllListeners("kill");(function(s){var st=s.readJSON("beeptest.state.json");st.start-=${secs};s.writeJSON("beeptest.state.json",st)})(require("Storage"))`);
}

test("watch off mid-test: closed where the log stops, not as a full 21.16", async h => {
  startAgo(h, 20, timeAt(h, 20, 2, 3) + 1); // shuttle 4 of level 2
  await h.wait(1500);
  switchedOff(h, 2000); // long enough for the whole test to have ended
  await h.load();
  assert(!h.eval(`global.beepTest&&beepTest.active()`));
  assert.eq([hist(h)[0].l, hist(h)[0].s], [2, 3]);
});

test("watch off for a minute mid-test: closed, no buzzing on from a later level", async h => {
  startAgo(h, 20, 30);
  await h.wait(1500);
  switchedOff(h, 60);
  spyBuzz(h);
  await h.load();
  assert(!h.eval(`global.beepTest&&beepTest.active()`), "not resumed");
  assert.eq([hist(h)[0].l, hist(h)[0].s], [1, 3]);
});

test("a quick restart mid-test (no kill) carries on", async h => {
  startAgo(h, 20, 30);
  await h.wait(1500);
  switchedOff(h, 5);
  await h.load();
  assert(h.eval(`global.beepTest&&beepTest.active()`), "resumed");
  assert.eq(hist(h), []);
});

test("app changes late in a test carry on (no log reading)", async h => {
  startAgo(h, 20, 300);
  await h.load(); // saves the time on "kill"
  h.tx('(function(S,o){S.open=function(n,m){if(m=="r")global.READ=n;return o.apply(S,arguments)}})(require("Storage"),require("Storage").open)');
  await h.load();
  assert(h.eval(`global.beepTest&&beepTest.active()`));
  assert.eq(h.eval("global.READ"), null, "didn't read the log");
});

test("a full storage doesn't stop the cues or leave the test stuck", async h => {
  // every write to the log fails from the start
  h.tx('(function(S,o){S.open=function(n,m){var f=o.apply(S,arguments);if(m!="r")f.write=function(){throw new Error("full")};return f}})(require("Storage"),require("Storage").open)');
  h.tx(`${BT}.start(20)`);
  spyBuzz(h);
  await h.wait(70000);
  assert.eq(h.eval(`${BT}.status().level`), 2);
  assert(h.eval("BUZZ.length") >= 8, "cues: " + h.eval("BUZZ.length"));
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.l, res.s], [2, 0]);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.eval('require("Storage").read("beeptest.state.json")===undefined'), true);
  h.errors.length = 0; // the logged "full" errors are expected
});

test("cancel: no result, log deleted, sensors off", async h => {
  h.tx(`${BT}.start(20,{gps:true})`);
  await h.wait(5000);
  const file = h.eval('require("Storage").readJSON("beeptest.state.json").file');
  h.tx(`${BT}.cancel()`);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(hist(h), []);
  assert.eq(h.eval(`require("Storage").list(/^beeptest\\.\\d+\\.csv/)`), [], "log erased: " + file);
  assert.eq(h.eval('require("Storage").read("beeptest.state.json")===undefined'), true);
  assert.eq([h.eval("HRM_USERS"), h.eval("GPS_USERS")], [{}, {}]);
});

test("level boundary: an exact sample when each level starts", async h => {
  startAgo(h, 20, 60);
  await h.wait(5000);
  const f = h.eval(`${BT}.stop(false)`).f;
  const row = readFile(h, f).split("\n").find(l => l.startsWith("63.0,"));
  assert(row, "a sample at 63.0 s");
  assert.eq(row.split(",").slice(3, 6), ["2", "0", "140.0"]);
});

test("the phone setting the clock mid-test doesn't move the test", async h => {
  // The emulator's clock can't be set, so stand in for the firmware: getTime()
  // gains OFF, and setTime() changes OFF. Timers carry on unaffected, as on the watch.
  h.tx('global.OFF=0;(function(g){global.getTime=function(){return g()+OFF}})(getTime);global.setTime=function(t){OFF+=t-getTime()}');
  const fake = h.eval("setTime.toString()");
  h.tx(`${BT}.start(20)`);
  assert(h.eval("setTime.toString()") != fake, "setTime watched during the test");
  spyBuzz(h);
  await h.wait(20000);
  h.tx("setTime(getTime()+3600)"); // the watch was an hour slow
  assert.near(h.eval(`${BT}.status().t`), 20, 0.1, "elapsed time after the clock moved on");
  await h.wait(20000);
  h.tx("setTime(getTime()-1.5)");
  await h.wait(24000);
  assert.near(h.eval(`${BT}.status().t`), 64, 0.1, "elapsed time");
  assert.eq(h.eval(`${BT}.status().level`), 2);
  assert.eq(h.eval("BUZZ.filter(function(b){return b[1]==300}).length"), 6, "every shuttle cued once");
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.l, res.s], [2, 0]);
  assert.eq(h.eval("setTime.toString()"), fake, "setTime put back");
  const log = BeepLog.parse(readFile(h, res.f));
  assert.near(log.startMs, res.t, 1, "export uses the corrected start");
  assert.near(log.startMs / 1000, st.start, 0.01);
  const ts = log.samples.map(s => s.t);
  for (let i = 1; i < ts.length; i++) assert(ts[i] - ts[i - 1] < 1.5 && ts[i] >= ts[i - 1], "no jump in the log at " + ts[i]);
});

test("GPS: logs speed and position, off again after", async h => {
  h.tx(`${BT}.start(20,{gps:true})`);
  assert.eq(h.eval("GPS_USERS"), { beeptest: 1 });
  await h.wait(2000);
  h.tx(`Bangle.emit("GPS",{fix:1,speed:8.3,lat:51.5,lon:-0.12})`);
  await h.wait(1000);
  assert.eq(h.eval(`${BT}.status().gpsSpeed`), 8.3);
  h.tx(`Bangle.emit("GPS",{fix:0,speed:NaN,lat:NaN,lon:NaN})`);
  await h.wait(1000);
  const f = h.eval(`${BT}.stop(false)`).f;
  assert.eq(h.eval("GPS_USERS"), {});
  const rows = readFile(h, f).split("\n").filter(l => /^\d/.test(l)).map(l => l.split(","));
  assert(rows.every(r => r.length == 9), "GPS columns on every row");
  assert(rows.some(r => r[6] == "8.3" && r[7] == "51.500000" && r[8] == "-0.120000"), "a fix");
  assert(rows.some(r => r[6] == "" && r[7] == ""), "no fix leaves them empty");
});

// ---------- any course, custom speeds ----------

/* The shuttles per level of a course and progression, worked out here
   from the rule (the fewest that make a level last over a minute) */
function rule(m, speeds) {
  return speeds.map(v => Math.floor(60 / (m * 3.6 / v)) + 1);
}
const levels = (start, inc) => Array.from({ length: 21 }, (_, i) => start + inc * i);

test("custom speeds: start + inc a level, and the tables they make", async h => {
  const sp = p => h.eval(`[1,2,3,21].map(function(l){return ${BT}.speed(l,${JSON.stringify(p)})})`);
  assert.eq(sp([8.5, 0.25]), [8.5, 8.75, 9, 13.5]);
  assert.eq(sp([10, 0]), [10, 10, 10, 10]);
  assert.eq(sp([6, 1]), [6, 7, 8, 26]);
  // known values: 20 m at 8.5 km/h is 8.47 s a shuttle, so 8 a minute
  assert.eq(h.eval(`${BT}.shuttles(20,[8.5,0.25]).slice(0,4)`), [8, 8, 8, 8]);
  assert.eq(h.eval(`${BT}.shuttles(18,[10,0])`), new Array(21).fill(10), "18 m at 10 km/h: 6.48 s, 10 a level");
  for (const [m, p] of [[20, [8.5, 0.25]], [15, [6, 1]], [18, [10, 0]], [40, [8, 0.5]], [5, [14, 2]]])
    assert.eq(h.eval(`${BT}.shuttles(${m},${JSON.stringify(p)})`), rule(m, levels(p[0], p[1])), `${m} m, ${p}`);
  for (const p of [[8.5, 0.25], [6, 1]])
    for (let l = 1; l <= 21; l++) {
      const d = timeAt(h, 18, l + 1, 0, JSON.stringify(p)) - timeAt(h, 18, l, 0, JSON.stringify(p));
      assert(d > 60 && d < 70, `18 m, ${p}, level ${l} lasts ${d}s`);
    }
});

test("any course: the standard speeds by the rule, 20 and 15 m by their tables", async h => {
  const std = levels(8, 0.5).map((v, i) => i == 0 ? 8 : 9 + 0.5 * (i - 1));
  for (const m of [5, 10, 18, 25, 40, 100])
    assert.eq(h.eval(`${BT}.shuttles(${m},0)`), rule(m, std), m + " m");
  assert.eq(h.eval(`${BT}.shuttles(20,0)`), h.eval(`${BT}.TESTS[20]`));
  assert.eq(h.eval(`${BT}.shuttles(15,0)`), h.eval(`${BT}.TESTS[15]`));
  assert.eq(h.eval(`${BT}.shuttleTime(18,1,0)`), 18 * 3.6 / 8);
});

test("courses and speeds: what's valid, and the text form", async h => {
  const course = m => h.eval(`${BT}.course(${JSON.stringify(m)})`);
  assert.eq([5, 18, 100].map(course), [5, 18, 100]);
  assert.eq([4, 101, 17.5, "18", null, -20].map(course), [null, null, null, null, null, null]);
  const prog = p => h.eval(`${BT}.prog(${JSON.stringify(p)})`);
  assert.eq([0, 1, 2, 3, 4, 5].map(prog), [0, 1, 2, 3, 4, 5], "3: the UK police test, 4: 8.5, 9.0, 9.5..., 5: police, printed");
  assert.eq([6, -1, 1.5, 3.5, "1", "3", "4", true, null].map(prog), [null, null, null, null, null, null, null, null, null]);
  assert.eq(prog([8.5, 0.25]), [8.5, 0.25]);
  assert.eq(prog([8.504, 0.255]), [8.5, 0.26], "rounded to 2 decimals");
  assert.eq(prog([2.996, 0]), [3, 0], "rounded, then checked");
  assert.eq(prog([8, -0.004]), [8, 0]);
  for (const p of [[2.99, 0], [25.01, 0], [8, -0.01], [8, 5.01], [8], [8, 0.5, 1], ["8", 0.5], [8, null], {}, "8.5+0.25"])
    assert.eq(prog(p), null, JSON.stringify(p));
  const text = p => h.eval(`${BT}.progText(${JSON.stringify(p)})`);
  assert.eq([0, 1, 2, 3, 4, [8.5, 0.25], [10, 0], [8, 0.5], [12.75, 1.25]].map(text), ["0", "1", "2", "3", "4", "8.5+0.25", "10+0", "8+0.5", "12.75+1.25"]);
});

test("a test on a custom course and speeds: the log, the status and the result", async h => {
  const p = [8.5, 0.25];
  startAgo(h, 18, timeAt(h, 18, 4, 3, JSON.stringify(p)) + 1, { p: JSON.stringify(p) });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [18, p]);
  assert(/^start,\d+,-?\d+,18,8\.5\+0\.25$/.test(readFile(h, st.file).split("\n")[0]), "the start line: " + readFile(h, st.file).split("\n")[0]);
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.m, s.level, s.shuttle, s.p, s.speed, s.shuttles], [18, 4, 3, p, 9.25, rule(18, [9.25])[0]]);
  await h.load(); // resumed by the boot file
  assert.eq(h.eval(`${BT}.status().level`), 4);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.p, res.l, res.s], [18, p, 4, 3]);
  assert.eq(hist(h)[0].p, p, "the history keeps it as JSON");
});

test("a bad course or speeds when starting: 20 m, the standard speeds", async h => {
  h.tx(`${BT}.start(17.5,{p:[99,0]})`);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().p]`), [20, 0]);
});

test("extreme custom tables (5 m at up to 125 km/h) work out without holding the watch up", async h => {
  const n = h.eval(`${BT}.shuttles(5,[25,5])`);
  assert.eq(n[20], 417, "level 21: 0.144 s a shuttle");
  const t0 = Date.now();
  for (let i = 0; i < 4; i++) h.eval(`${BT}.position(5,${300 * i + 0.5},[25,5]).level`);
  assert.eq(h.eval(`${BT}.position(5,1e9,[25,5]).done`), true);
  assert.eq(h.eval(`${BT}.shuttles(100,[3,0])`), new Array(21).fill(1), "100 m at 3 km/h: one 2 minute shuttle a level");
  assert(Date.now() - t0 < 5000, "quick");
});

// ---------- 8.5, 9.0, 9.5... (progression 4) ----------

test("8.5, 9.0, 9.5... (p 4): its speeds, and shuttles by the rule on 20, 15 and 18 m", async h => {
  const sp = h.eval(`[1,2,3,4,20,21].map(function(l){return ${BT}.speed(l,4)})`);
  assert.eq(sp, [8.5, 9, 9.5, 10, 18, 18.5]);
  assert.eq(h.eval(`${BT}.PROGS[4]`), [8.5, 9]);
  // worked out by hand: 20 m at 8.5 km/h is 8.47 s a shuttle, so 7 is
  // 59.3 s and a level needs 8; at 9, 8 s (8 is 64 s); at 18.5, 3.89 s
  // (15 is 58.4 s, so 16). 15 m at 8.5: 6.35 s (9 is 57.2 s, so 10); at 9,
  // 6 s, where 10 is a minute exactly, not over it (11); at 18.5, 2.92 s (21).
  const n20 = h.eval(`${BT}.shuttles(20,4)`), n15 = h.eval(`${BT}.shuttles(15,4)`);
  assert.eq([n20.length, n20[0], n20[1], n20[2], n20[20]], [21, 8, 8, 8, 16]);
  assert.eq([n15.length, n15[0], n15[1], n15[2], n15[20]], [21, 10, 11, 11, 21]);
  const v = levels(8.5, 0.5).map((x, i) => i == 0 ? 8.5 : 9 + 0.5 * (i - 1));
  for (const m of [20, 15, 18]) {
    assert.eq(h.eval(`${BT}.shuttles(${m},4)`), rule(m, v), m + " m: the rule");
    for (let l = 1; l <= 21; l++) {
      const d = timeAt(h, m, l + 1, 0, 4) - timeAt(h, m, l, 0, 4);
      assert(d > 60 && d < 68, `${m} m level ${l} lasts ${d}s`);
    }
  }
  assert.near(h.eval(`${BT}.shuttleTime(20,1,4)`), 20 * 3.6 / 8.5, 1e-9);
  assert.near(h.eval(`${BT}.shuttleTime(15,21,4)`), 15 * 3.6 / 18.5, 1e-9);
  // not the standard table on 20 or 15 m, and any course is its own
  assert(JSON.stringify(n20) != JSON.stringify(h.eval(`${BT}.TESTS[20]`)));
  assert.eq(h.eval(`${BT}.courseFor(18,4)`), 18);
  // the end: every shuttle of every level (248 on 20 m, 327 on 15 m), 21.16 and 21.21
  assert.eq(h.eval(`(function(b){var p=b.position(20,1e9,4),r=b.result(20,p,4);return [p.total,r.l,r.s]})(${BT})`), [248, 21, 16]);
  assert.eq(h.eval(`(function(b){var p=b.position(15,1e9,4),r=b.result(15,p,4);return [p.total,r.l,r.s]})(${BT})`), [327, 21, 21]);
});

test("8.5, 9.0, 9.5... (p 4): a test keeps it in its log, status and result", async h => {
  startAgo(h, 20, timeAt(h, 20, 2, 3, 4) + 1, { p: 4 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [20, 4]);
  assert(/^start,\d+,-?\d+,20,4$/.test(readFile(h, st.file).split("\n")[0]), "the start line: " + readFile(h, st.file).split("\n")[0]);
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.p, s.speed, s.shuttles], [2, 3, 4, 9, 8]);
  await h.load();
  assert.eq(h.eval(`${BT}.status().level`), 2);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.p, res.l, res.s, res.d], [20, 4, 2, 3, (8 + 3) * 20]);
  assert.eq(hist(h)[0].p, 4);
});

// ---------- custom tables ("t8.5x7;9x8": each level's km/h and shuttles) ----------

/* When each level of table t starts on an m metre course, and the end
   (at[levels]): the seconds added a shuttle at a time, as the engine adds
   them, worked out here from the table's own numbers */
function tableAt(m, t) {
  const at = [0];
  let x = 0;
  for (const [v, n] of levelsOf(t)) { for (let i = 0; i < n; i++) x += m * 3.6 / v; at.push(x); }
  return at;
}
const q = s => JSON.stringify(s);
/* [level, shuttle, total, done] and the result [l, s] t s into a test on table p */
const atT = (h, m, t, p) => h.eval(`(function(b){var p=b.position(${m},${t},${q(p)}),r=b.result(${m},p,${q(p)});` +
  `return [p.level,p.shuttle,p.total,p.done,r.l,r.s]})(${BT})`);

test("custom table: each level's speed, shuttles and seconds a shuttle are the table's, on any course", async h => {
  const { T3, T21 } = TABLES;
  // worked out by hand: 20 m at 8.5 km/h is 8.47 s a shuttle, at 9 8 s, at 9.5 7.58 s
  assert.eq(h.eval(`${BT}.shuttles(20,${q(T3)})`), [7, 8, 8]);
  assert.eq(h.eval(`[1,2,3].map(function(l){return ${BT}.speed(l,${q(T3)})})`), [8.5, 9, 9.5]);
  assert.near(h.eval(`${BT}.shuttleTime(20,1,${q(T3)})`), 8.4706, 1e-4);
  assert.eq(h.eval(`${BT}.shuttleTime(20,2,${q(T3)})`), 8);
  assert.near(tableAt(20, T3)[1], 59.294, 1e-3, "level 2 at 59.3 s");
  assert.near(tableAt(20, T3)[3], 59.294 + 64 + 60.632, 1e-3, "the end at 3:03.9");
  for (const [m, t] of [[20, T3], [18, T3], [20, T21], [18, T21], [5, T21], [100, T21]]) {
    const lv = levelsOf(t), at = tableAt(m, t);
    assert.eq(h.eval(`${BT}.shuttles(${m},${q(t)})`), lv.map(l => l[1]), `${m} m, ${t.slice(0, 12)}...`);
    assert.eq(h.eval(`${BT}.courseFor(${m},${q(t)})`), m, "its own course");
    // (compared on the watch, exactly: the speeds as hundredths, k / 100
    // being the nearest double, as the phone has them)
    const k = q(lv.map(l => Math.round(l[0] * 100)));
    assert.eq(h.eval(`(function(b,p,k){var o=[];for(var l=1;l<=k.length;l++){var v=k[l-1]/100;` +
      `if(b.speed(l,p)!==v||b.shuttleTime(${m},l,p)!==${m}*3.6/v)o.push(l)}return o})(${BT},${q(t)},${k})`), [],
      "the levels whose km/h or seconds a shuttle aren't the table's");
    // each level starts where the table puts it, on its first shuttle, and
    // its last shuttle is the one before
    for (let l = 1; l <= lv.length; l++) {
      assert.near(timeAt(h, m, l, 0, q(t)), at[l - 1], 1e-9, "level " + l + " starts");
      assert.eq(atT(h, m, at[l - 1] + 0.001, t).slice(0, 2), [l, 0], "level " + l);
      if (l > 1) assert.eq(atT(h, m, at[l - 1] - 0.001, t).slice(0, 2), [l - 1, lv[l - 2][1] - 1], "before level " + l);
    }
    // the end after the last level: every shuttle, and the last level's last
    const total = lv.reduce((a, l) => a + l[1], 0), last = lv.length;
    assert.eq(atT(h, m, at[last] - 0.001, t), [last, lv[last - 1][1] - 1, total - 1, false, last, lv[last - 1][1] - 1]);
    assert.eq(atT(h, m, at[last] + 0.001, t), [last, lv[last - 1][1], total, true, last, lv[last - 1][1]]);
    assert.eq(atT(h, m, 1e9, t), [last, lv[last - 1][1], total, true, last, lv[last - 1][1]]);
    assert.near(h.eval(`${BT}.position(${m},1e9,${q(t)}).nextAt`), at[last], 1e-9, "ends at " + at[last]);
  }
  assert.eq(h.eval(`${BT}.courseFor(17.5,${q(T3)})`), 20, "a bad course: 20 m");
});

test("custom table: one level, and 21 (the most)", async h => {
  const { T1, T21 } = TABLES;
  // one level: 5 shuttles of 20 m at 10 km/h, 7.2 s each, 36 s
  assert.eq(h.eval(`${BT}.shuttles(20,${q(T1)})`), [5]);
  assert.eq(atT(h, 20, 7.1, T1), [1, 0, 0, false, 0, 0]);
  assert.eq(atT(h, 20, 7.3, T1), [1, 1, 1, false, 1, 1]);
  assert.eq(atT(h, 20, 35.9, T1), [1, 4, 4, false, 1, 4]);
  assert.eq(atT(h, 20, 36.1, T1), [1, 5, 5, true, 1, 5]);
  // 21 levels, 1 to 99 shuttles: 21.99 at the end, 99 shuttles of 18 m at
  // 19.05 km/h (3.4 s each) in the last
  assert.eq(h.eval(`${BT}.shuttles(18,${q(T21)}).length`), 21);
  const at = tableAt(18, T21);
  assert.near(at[21] - at[20], 99 * 18 * 3.6 / 19.05, 1e-9, "level 21's length");
  assert.eq(atT(h, 18, 1e9, T21).slice(3), [true, 21, 99]);
  // level 2 is one shuttle: 1.1 from its start to level 3's
  assert.eq(atT(h, 18, at[1] + 0.001, T21).slice(0, 2), [2, 0]);
  assert.eq(atT(h, 18, at[2] - 0.001, T21), [2, 0, 7, false, 2, 0], "the end of level 1 is 2.0");
  assert.eq(atT(h, 18, at[2] + 0.001, T21), [3, 0, 8, false, 3, 0], "level 3 began: 3.0");
});

test("custom table: what's valid (only its own form), and the text form", async h => {
  const prog = p => h.eval(`${BT}.prog(${q(p)})`);
  const ok = ["t8.5x7", "t3x1", "t25x99", "t8.55x7", "t12.75x10;13x10", TABLES.T3, TABLES.T21, TABLES.T1,
    "t" + new Array(21).fill("24.99x99").join(";")];
  for (const t of ok) assert.eq(prog(t), t, t);
  assert.eq(ok[ok.length - 1].length, 189, "the longest there is");
  const bad = {
    "22 levels": "t" + new Array(22).fill("9x8").join(";"),
    "speed 2.99": "t2.99x7", "speed 25.01": "t25.01x7", "speed 0": "t0x7",
    "shuttles 0": "t8.5x0", "shuttles 100": "t8.5x100", "shuttles 1.5": "t8.5x1.5",
    "a trailing ;": "t8.5x7;", "a leading ;": "t;8.5x7", "an empty level": "t8.5x7;;9x8",
    "8.50, not as String() writes it": "t8.50x7", "08.5": "t08.5x7", "7.0 shuttles": "t8.5x7.0", "07 shuttles": "t8.5x07",
    "3 decimals": "t8.505x7", "1e1": "t1e1x7", "+8.5": "t+8.5x7", "8,5": "t8,5x7", "a space": "t8.5x7 ", "a space after t": "t 8.5x7",
    "no shuttles": "t8.5", "no x": "t8.5;9", "two x": "t8.5x7x1", "nothing": "t", "no t": "8.5x7", "T": "T8.5x7",
    "empty": "", "hex": "t0x10x7", "Infinity": "tInfinityx7", "negative": "t-8.5x7", "a 2nd level bad": "t8.5x7;2x7",
    "far too long": "t" + new Array(300).fill("9x8").join(";")
  };
  for (const [why, t] of Object.entries(bad)) assert.eq(prog(t), null, why + ": " + JSON.stringify(t.slice(0, 40)));
  assert.eq(h.eval(`${BT}.progText(${q(TABLES.T21)})`), TABLES.T21, "the same string as text");
  // the speeds as the phone has them: 3.26 is 326 / 100, not what +"3.26" gives on the watch
  assert.eq(h.eval(`${BT}.speed(1,"t3.26x7")===326/100`), true);
  assert.eq(h.eval(`${BT}.speed(2,"t8x1;14.65x7")===1465/100`), true);
});

/* tests/fixtures/table-strings.json (make.js, from lib.js in node), which
   the phone's tests (android/tests/tables.rs) hold src/tables.rs to as
   well: the emulator takes and refuses the same strings, one by one, and
   has the same levels for each valid one (each speed exactly k / 100 on
   the watch too). And each table the phone makes of custom speeds at their
   first edit (the same string, byte for byte, tables.rs checks) is taken
   and runs as those custom speeds' levels: the same speeds, shuttles and
   level starts, exactly. */
test("custom table: the strings shared with the phone, taken and refused alike", async h => {
  const fx = JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "fixtures/table-strings.json"), "utf8"));
  let ok = 0;
  for (const c of fx.strings) {
    const got = h.eval(`(function(p){var t=${BT}.prog(p);if(t!==p)return t===undefined?null:"other";` +
      `var n=${BT}.shuttles(20,p),o=[];for(var l=1;l<=n.length;l++)o.push([${BT}.speed(l,p)*100,n[l-1],` +
      `${BT}.shuttles(18,p)[l-1],${BT}.shuttleTime(20,l,p),${BT}.shuttleTime(18,l,p)]);return o;})(${q(c.p)})`);
    const why = JSON.stringify(c.p.slice(0, 50));
    if (!c.ok) { assert.eq(got, null, why + ": refused"); continue; }
    ok++;
    assert(Array.isArray(got) && got.length == c.levels.length, why + ": " + JSON.stringify(got));
    const exact = h.eval(`(function(p,cs){for(var l=1;l<=cs.length;l++)if(${BT}.speed(l,p)!==cs[l-1]/100)return l;` +
      `return 0;})(${q(c.p)},${q(c.levels.map(lv => lv[0]))})`);
    assert.eq(exact, 0, why + ": each speed exactly k / 100");
    c.levels.forEach((lv, i) => {
      assert.eq([Math.round(got[i][0]), got[i][1], got[i][2]], [lv[0], lv[1], lv[1]], why + " level " + (i + 1));
      assert.near(got[i][3], +lv[2], 1e-9, why + " level " + (i + 1) + " on 20 m");
      assert.near(got[i][4], +lv[3], 1e-9, why + " level " + (i + 1) + " on 18 m");
    });
    assert.near(h.eval(`${BT}.position(20,1e9,${q(c.p)}).nextAt`), +c.levels[c.levels.length - 1][4], 1e-6,
      why + ": its end on 20 m");
  }
  assert(ok >= 20 && fx.strings.length - ok >= 60, `${ok} valid of ${fx.strings.length}`);
  for (const c of fx.made) {
    const why = `${c.m} m, ${c.from}: ${c.p.slice(0, 30)}`;
    assert.eq(h.eval(`${BT}.prog(${q(c.p)})`), c.p, why + ": taken");
    // each level the same speed and shuttles; its end where the custom
    // speeds' next level starts (or end, with all 21)
    const same = h.eval(`(function(m,p,c){var b=${BT},n=b.shuttles(m,p).slice(),k=b.shuttles(m,c).slice(),L=n.length;` +
      `for(var l=1;l<=L;l++)if(b.speed(l,p)!==b.speed(l,c)||n[l-1]!==k[l-1])return "level "+l;` +
      `var e=b.position(m,1e9,p).nextAt,x=b.position(m,L<k.length?e:1e9,c);` +
      `if(L<k.length?x.level!==L+1||x.shuttle!==0||x.shuttleStart!==e:x.nextAt!==e)return "the end, "+e;` +
      `return [L,k.length,L<k.length?b.speed(L+1,c):0];})(${c.m},${q(c.p)},${q(c.from)})`);
    assert(Array.isArray(same), why + ": " + same + " differs");
    assert(same[0] >= 1 && same[0] <= same[1], why + ": " + same);
    if (same[0] < same[1]) assert(same[2] > 25, why + ": only levels past 25 km/h left out");
  }
});

test("custom table: the cache of level starts follows whichever course and progression is asked for", async h => {
  const { T3, T21 } = TABLES;
  const want = [atT(h, 20, 100, T3), atT(h, 18, 100, T21), atT(h, 20, 100, 0), atT(h, 18, 100, [8.5, 0.25])];
  // asked for in turn, each answer is still its own
  for (let i = 0; i < 3; i++)
    assert.eq([atT(h, 20, 100, T3), atT(h, 18, 100, T21), atT(h, 20, 100, 0), atT(h, 18, 100, [8.5, 0.25])], want);
  // 100 s in: 20 m on T3, level 2 from 59.29 s, 8 s a shuttle, so 2.5;
  // 18 m on T21, level 3 (7.08 s a shuttle at 9.15 km/h) from 7 shuttles at
  // 8.05 and 1 at 8.6, 63.9 s
  const at = tableAt(18, TABLES.T21);
  assert.eq(want.slice(0, 2).map(w => w.slice(0, 2)), [[2, Math.floor((100 - tableAt(20, T3)[1]) / 8)],
    [3, Math.floor((100 - at[2]) / (18 * 3.6 / 9.15))]]);
  assert.eq(want[0][1], 5);
  assert.eq(want[2].slice(0, 2), [2, 4], "the standard 20 m test: 2.4 at 100 s");
});

test("counts: a test's course and shuttles as courseFor() and shuttles() give them, the tables kept left as they were", async h => {
  const { T3, T21 } = TABLES;
  h.eval(`${BT}.shuttles(18,${q(T21)})`);
  const kept = h.eval(`${BT}.kept()`);
  assert.eq(kept, ["18/" + T21, T21]);
  for (const [m, p] of [[20, T3], [18, T3], [7, T21], [20, 0], [15, 0], [20, 3], [18, 4], [18, [8.5, 0.25]],
    [20, undefined], [20, "t8.50x7"], [200, 1]]) {
    const got = h.eval(`${BT}.counts(${m},${q(p)})`);
    assert.eq(h.eval(`${BT}.kept()`), kept, `${m} ${q(p)} leaves the kept tables`);
    const want = h.eval(`(function(b){var p=b.prog(${q(p)})||0,m=b.courseFor(${m},p);return {m:m,n:b.shuttles(m,p)};})(${BT})`);
    assert.eq(got, want, `${m} ${q(p)}`);
    h.eval(`${BT}.shuttles(18,${q(T21)})`);
  }
  // the kept table's own counts, from it
  assert.eq(h.eval(`${BT}.counts(18,${q(T21)}).n.length`), 21);
});

test("custom table: a test on one keeps it in its state, log, status and result, and resumes", async h => {
  const t = TABLES.T21, at = tableAt(18, t);
  startAgo(h, 18, at[3] + 2 * 18 * 3.6 / 9.7 + 1, { p: q(t) });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [18, t], "the state has the string");
  assert.eq(readFile(h, st.file).split("\n")[0].split(",").slice(3), ["18", t], "the start line's fifth field");
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.m, s.level, s.shuttle, s.shuttles, s.p, s.speed, s.total], [18, 4, 2, 12, t, 9.7, 7 + 1 + 8 + 2]);
  assert.eq(h.eval(`${BT}.info().p`), t);
  await h.load(); // the clock: the boot file resumes it
  assert.eq(h.eval(`[${BT}.status().level,${BT}.status().shuttle]`), [4, 2]);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.p, res.l, res.s, res.d], [18, t, 4, 2, 18 * 18]);
  assert.eq(hist(h)[0].p, t, "the history keeps the string");
  // a bad table when starting: the standard speeds
  h.tx(`${BT}.start(20,{p:"t8.50x7"})`);
  assert.eq(h.eval(`${BT}.status().p`), 0);
});

test("custom table: run to its end after the last level, every cue on the table's times", async h => {
  // 10 m: 2 shuttles at 12 km/h (3 s), 1 at 14.4 (2.5 s), 2 at 18 (2 s): 12.5 s
  const t = TABLES.SHORT, at = tableAt(10, t);
  assert.near(at[3], 12.5, 1e-9);
  spyBuzz(h);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(10,{p:${q(t)}})`);
  await h.wait(12000);
  assert(h.eval(`${BT}.active()`), "still on its last shuttle");
  assert.eq(h.eval(`[${BT}.status().level,${BT}.status().shuttle,${BT}.status().shuttles]`), [3, 1, 2]);
  await h.wait(1500);
  assert(!h.eval(`${BT}.active()`), "it ended after level 3");
  const res = hist(h)[0];
  assert.eq([res.m, res.p, res.l, res.s, res.d, res.dur], [10, t, 3, 2, 50, 13]);
  const buzz = h.eval("BUZZ").map(([x, l]) => [x - t0, l]);
  const level = buzz.filter(b => b[1] == 250).map(b => b[0]), shuttle = buzz.filter(b => b[1] == 300).map(b => b[0]);
  assert.eq(level.length, 3 * 3, "three buzzes at each of the 3 levels");
  [0, 1, 2].forEach(l => assert.near(level[l * 3], at[l], 0.03, "level " + (l + 1)));
  assert.eq(shuttle.length, 5 - 3, "a buzz for every other shuttle");
  assert.near(shuttle[0], 3, 0.03);
  assert.near(shuttle[1], 10.5, 0.03);
  const log = BeepLog.parse(readFile(h, res.f));
  assert.eq([log.course, log.end.level, log.end.shuttle, log.end.dist], [10, 3, 2, 50]);
  assert.near(log.end.t, 12.5, 0.06);
});

// ---------- alternating levels ("a2x50:0": back 2 levels for 50% of one) ----------

/* The levels run, in order, as [level, shuttles, in a step back], by
   asking position() at the start of each shuttle */
function order(h, m, p) {
  return h.eval(`(function(b,o,t,r,k){while(!(r=b.position(${m},t,${q(p)})).done){` +
    `if(!r.shuttle)o.push([r.level,r.of,r.up?1:0]);t=r.nextAt+1e-6;}return o;})(${BT},[],0)`);
}

test("alternating levels: 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4... with 2 back, the steps back half as long", async h => {
  const run = order(h, 20, "a2x50:0");
  assert.eq(run.slice(0, 11).map(r => r[0]), [1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4]);
  assert.eq(run.length, 21 + 19, "a step back after each level from 2 to 20");
  assert.eq(run[run.length - 1], [21, 16, 0], "the last level ends it");
  // half of 7 and of 9 shuttles is a whole one more (3.5: 4, 4.5: 5)
  assert.eq(run.slice(0, 11).map(r => r[1]), [7, 8, 4, 8, 4, 9, 4, 9, 4, 10, 5]);
  assert.eq(run.map(r => r[2]).slice(0, 5), [0, 0, 1, 0, 1]);
  // other steps and lengths, at least a shuttle, never below level 1
  assert.eq(order(h, 20, "a1x100:0").slice(0, 7).map(r => r.slice(0, 2)), [[1, 7], [2, 8], [1, 7], [3, 8], [2, 8], [4, 9], [3, 8]]);
  assert.eq(order(h, 20, "a2x200:0").slice(0, 7).map(r => r.slice(0, 2)), [[1, 7], [2, 8], [1, 14], [3, 8], [1, 14], [4, 9], [2, 16]], "twice over");
  assert.eq(order(h, 20, "a20x1:0").filter(r => r[2]).every(r => r[0] == 1 && r[1] == 1), true);
  assert.eq(order(h, 15, "a3x33:3").slice(0, 8).map(r => r.slice(0, 2)), [[1, 7], [2, 8], [1, 2], [3, 8], [1, 2], [4, 8], [1, 2], [5, 9]]);
  assert.eq(order(h, 20, "a2x50:" + TABLES.T1), [[1, 5, 0]], "a table of one level has nowhere to go back to");
});

test("alternating levels: the strings shared with the phone, taken and refused alike", async h => {
  const fx = JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "fixtures/table-strings.json"), "utf8"));
  for (const c of fx.alts) assert.eq(h.eval(`${BT}.prog(${q(c.p)})===${q(c.p)}`), c.ok, JSON.stringify(c.p));
  assert.eq(h.eval(`[${BT}.withAlt(3,"4x20"),${BT}.withAlt([8.5,0.25],"nope"),${BT}.withAlt("a4x20:3"),${BT}.alt("a4x20:3"),${BT}.base("a4x20:3")]`),
    ["a4x20:3", "a2x100:8.5+0.25", 3, "4x20", 3]);
  // an old result's counts leave the running test's table kept
  h.eval(`${BT}.shuttles(18,${q("a2x50:" + TABLES.T21)})`);
  const kept = h.eval(`${BT}.kept()`);
  assert.eq(h.eval(`[${BT}.counts(20,${q("a2x50:" + TABLES.T3)}).n,${BT}.ran(20,${q("a2x50:" + TABLES.T3)},3,1)]`), [[7, 8, 8], 20 * (7 + 8 + 4 + 1)]);
  assert.eq(h.eval(`${BT}.kept()`), kept);
});

test("alternating levels: a test stopped in a step back scores the level before it to its end, and the log has the level run", async h => {
  // 4 to its end is 324.2 s; 350 s is in the step back to level 2 (after 3 shuttles of 7.2 s... at 8 s each)
  startAgo(h, 20, 350, { p: q("a2x50:0") });
  const s = h.eval(`${BT}.status()`), f = s.f;
  assert.eq([s.level, s.shuttle, s.shuttles, s.up, s.next, s.alt, s.speed], [2, 3, 4, 4, 5, "2x50", 9]);
  assert.eq(readFile(h, f).split("\n")[0].split(",").slice(3), ["20", "a2x50:0"]);
  const r = h.eval(`${BT}.stop(false)`);
  assert.eq([r.l, r.s, r.d, r.p], [5, 0, 43 * 20, "a2x50:0"]);
  assert.eq(readFile(h, f).trim().split("\n").slice(-2)[0].split(",").slice(3, 5), ["2", "3"]);
  assert.eq(h.errors, []);
});

test("alternating levels: a level's 0 is reached at the end of the step back before it", async h => {
  // 40 shuttles to the end of level 4, 4 of the step back to level 2 after it
  const score = (l, s, d, p, m) => h.eval(`${BT}.score(${m || 20},${q(p === undefined ? "a2x50:0" : p)},${l},${s},${d})`);
  assert.eq([39, 40, 41, 43, 44, 45].map(n => score(n < 40 ? 4 : 5, n < 40 ? 8 : n > 44 ? 1 : 0, n * 20)),
    ["4.8", "4.9", "4.9+1", "4.9+3", "5.0", "5.1"]);
  // none after level 1, nor in any other test; without the distance (an edited score) the level is reached
  assert.eq([score(2, 0, 140), score(5, 0), score(4, 9), score(5, 0, 640, 0)], ["2.0", "5.0", "5.0", "5.0"]);
  // the police test, on its own 15 m: 52 to the end of level 5, then half of level 3's 8
  assert.eq([52, 54, 56].map(n => score(6, 0, n * 15, "a2x50:3")), ["5.9", "5.9+2", "6.0"]);
  assert.eq(h.errors, []);
});

test("alternating levels: run to its end, a level's cue at each change of level", async h => {
  // levels of 2, 1 and 2 shuttles (3, 2.5 and 2 s): 1, 2, 1 (one shuttle), 3
  spyBuzz(h);
  h.tx(`${BT}.start(10,{p:${q("a1x50:" + TABLES.SHORT)}})`);
  await h.wait(17000);
  assert.eq(h.eval(`${BT}.active()`), false);
  const t = h.eval('require("Storage").readJSON("beeptest.json")')[0];
  assert.eq([t.l, t.s, t.d, t.dur], [3, 2, 60, 16]);
  const buzz = h.eval("BUZZ"), at = buzz.map(b => +(b[0] - buzz[0][0]).toFixed(1));
  for (const x of [0, 6, 8.5, 11.5]) assert.eq(at.filter(a => a > x - 0.06 && a < x + 0.95).length, 3, `a level's cue at ${x}: ${at}`);
  assert.eq(h.errors, []);
});

// ---------- interval training ("i4x240x180": 4 x 4 minutes hard, 3 minutes of recovery after each) ----------

test("intervals: the strings shared with the phone, taken and refused alike; no speeds, distance or alternating", async h => {
  const fx = JSON.parse(require("fs").readFileSync(require("path").join(__dirname, "fixtures/table-strings.json"), "utf8"));
  for (const c of fx.intervals) assert.eq(h.eval(`${BT}.prog(${q(c.p)})===${q(c.p)}`), c.ok, JSON.stringify(c.p));
  const p = q("i4x240x180");
  assert.eq(h.eval(`[${BT}.withAlt(${p},"2x50"),${BT}.base(${p}),${BT}.speed(3,${p}),${BT}.ran(20,${p},3,1),${BT}.courseFor(18,${p}),${BT}.isPolice(${p})]`),
    ["i4x240x180", "i4x240x180", 0, 0, 18, false]);
});

test("intervals: each is a hard part and a recovery, and more follow the planned ones, to 3 hours", async h => {
  const at = t => h.eval(`(function(p){return [p.level,p.shuttle,p.shuttleStart,p.nextAt,p.next,p.done]})(${BT}.position(20,${t},"i4x240x180"))`);
  assert.eq(at(0), [1, 0, 0, 240, 2, false]);
  assert.eq(at(239.9), [1, 0, 0, 240, 2, false]);
  assert.eq(at(240), [1, 1, 240, 420, 2, false]);
  assert.eq(at(420), [2, 0, 420, 660, 3, false]);
  assert.eq(at(4 * 420 + 1), [5, 0, 1680, 1920, 6, false], "a fifth, unasked");
  assert.eq(h.eval(`[${BT}.shuttles(20,"i4x240x180").length,${BT}.shuttles(20,"i6x1200x600").length,${BT}.shuttles(20,"i1x30x30").length]`), [25, 6, 99]);
  assert.eq(at(25 * 420).slice(5), [true]);
  // how many were run, by a result's level and shuttle
  const score = (l, s) => h.eval(`${BT}.score(20,"i4x240x180",${l},${s},0)`);
  assert.eq([score(0, 0), score(1, 1), score(4, 1), score(5, 0), score(5, 1), score(25, 2)], ["0", "1", "4", "4", "5", "25"]);
});

test("intervals: a warm-up is level 0, before the first, and scores nothing", async h => {
  const at = t => h.eval(`(function(p){return [p.level,p.shuttle,p.total,p.shuttleStart,p.nextAt,p.next,p.of]})(${BT}.position(20,${t},"i4x240x180x600"))`);
  assert.eq(at(-3), [0, 0, 0, 0, 600, 1, 1]);
  assert.eq(at(599.9), [0, 0, 0, 0, 600, 1, 1]);
  assert.eq(at(600), [1, 0, 1, 600, 840, 2, 2]);
  assert.eq(at(840), [1, 1, 2, 840, 1020, 2, 2]);
  assert.eq(at(600 + 4 * 420), [5, 0, 9, 2280, 2520, 6, 2]);
  assert.eq(h.eval(`${BT}.shuttles(20,"i4x240x180x600").length`), 24, "the warm-up is in the three hours");
  // from it into the first hard part, with its cue and a lap's sample
  spyBuzz(h);
  startAgo(h, 20, 58, { p: q("i2x60x30x60") });
  const f = h.eval(`${BT}.status().f`);
  h.tx('Bangle.emit("HRM",{bpm:120,confidence:90})');
  assert.eq(h.eval(`[${BT}.status().level,${BT}.status().dur]`), [0, 60]);
  await h.wait(3000);
  assert.eq(h.eval(`[${BT}.status().level,${BT}.status().shuttle]`), [1, 0]);
  assert.eq(h.eval("BUZZ").length, 3 + 3);
  const lines = readFile(h, f).trim().split("\n");
  assert(lines.includes("60.0,120,90,1,0,0.0") && lines.some(l => /^5\d\.\d,120,90,0,0,0\.0$/.test(l)), lines.slice(-5).join(" "));
  const r = h.eval(`${BT}.stop(false)`);
  assert.eq([r.l, r.s, h.eval(`${BT}.score(20,"i2x60x30x60",${r.l},${r.s},0)`)], [0, 0, "0"]);
  assert.eq(h.errors, []);
});

test("intervals: a test, its log a lap a part, without turns, treadmill or distance, going on past the last planned until it's stopped", async h => {
  // 2 x 60 s with 30 s; the second's recovery is over at 180 s
  spyBuzz(h);
  startAgo(h, 20, 178, { p: q("i2x60x30") });
  const f = h.eval(`${BT}.status().f`);
  assert.eq(readFile(h, f).split("\n")[0].split(",").slice(3), ["20", "i2x60x30"]);
  h.tx('Bangle.emit("HRM",{bpm:171,confidence:90})');
  await h.wait(3000);
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.iv.n, s.dist, s.speed, s.tm, s.turn], [3, 0, 2, 0, 0, 0, undefined]);
  assert.eq(h.eval("BUZZ").length, 3 + 3, "the start's, then an interval's start");
  const lines = readFile(h, f).trim().split("\n");
  assert(lines.includes("180.0,171,90,3,0,0.0"), "a sample as it starts: " + lines.slice(-4));
  const r = h.eval(`${BT}.stop(false)`);
  assert.eq([r.l, r.s, r.d, r.p, r.max, r.tm], [3, 0, 0, "i2x60x30", 171, undefined]);
  assert(/^end,18\d\.\d,3,0,0,171,171$/.test(readFile(h, f).trim().split("\n").pop()));
  assert.eq(h.errors, []);
});

test("intervals: the recovery starts with a buzz and a sample; turn detection and treadmill asked for are off", async h => {
  spyBuzz(h);
  h.tx(`${BT}.start(20,{p:${q("i4x60x30")},ms:2,tm:7,start:Date.now()-58500})`);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json",1)');
  assert.eq([st.ms, st.tm], [0, undefined]);
  await h.wait(3000);
  assert.eq(h.eval("BUZZ").map(b => b[1]), [250, 250, 250, 300]);
  assert(readFile(h, st.file).includes("\n60.0,0,0,1,1,0.0\n"));
  const r = h.eval(`${BT}.stop(false)`);
  assert.eq([r.l, r.s], [1, 1], "one done");
  assert.eq(h.errors, []);
});

// ---------- the UK police 15 m test (progression 3) ----------

/* Its table, written out here rather than read from lib.js: [shuttles,
   seconds a shuttle] for levels 1 to 17, timed from the College of
   Policing's own recording. */
const POLICE = [[7, 6.826], [8, 6.429], [8, 6.075], [8, 5.752], [9, 5.47], [9, 5.213], [10, 4.976], [10, 4.757],
  [10, 4.561], [11, 4.377], [11, 4.21], [12, 4.049], [12, 3.907], [13, 3.777], [13, 3.648], [13, 3.534], [14, 3.42]];
/* When each level starts, and the end (at[13]): the seconds added a
   shuttle at a time, as the engine adds them */
const policeAt = (() => {
  const at = [0];
  let t = 0;
  for (const [n, d] of POLICE) { for (let i = 0; i < n; i++) t += d; at.push(t); }
  return at;
})();
/* [level, shuttle, total, done] and the result [l, s] t s into a police test */
const policeAtT = (h, t, m) => h.eval(`(function(b){var p=b.position(${m || 15},${t},3),r=b.result(${m || 15},p,3);` +
  `return [p.level,p.shuttle,p.total,p.done,r.l,r.s]})(${BT})`);

test("police test: 17 levels, each its own shuttles and seconds a shuttle, the speed from them", async h => {
  assert.eq(h.eval(`${BT}.shuttles(15,3)`), POLICE.map(r => r[0]));
  assert.eq(h.eval(`[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17].map(function(l){return ${BT}.shuttleTime(15,l,3)})`), POLICE.map(r => r[1]));
  h.eval(`[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17].map(function(l){return ${BT}.speed(l,3)})`)
    .forEach((v, i) => assert.near(v, 15 * 3.6 / POLICE[i][1], 1e-9, "level " + (i + 1) + "'s km/h"));
  assert.near(h.eval(`${BT}.speed(1,3)`), 7.91, 0.005, "7.9 km/h at level 1");
  assert.eq(h.eval(`${BT}.position(15,1e9,3).total`), 178, "178 shuttles in all");
  for (let l = 1; l <= 17; l++) {
    // each level starts where the table says, on its first shuttle
    assert.eq(policeAtT(h, policeAt[l - 1] + 0.001).slice(0, 2), [l, 0], "level " + l);
    const next = l < 17 ? timeAt(h, 15, l + 1, 0, 3) : timeAt(h, 15, 17, 14, 3); // (there's no level 18)
    assert.near(next - timeAt(h, 15, l, 0, 3), POLICE[l - 1][0] * POLICE[l - 1][1], 1e-9, "level " + l + "'s length");
  }
  // always 15 m: any course, or none, is the same test
  for (const m of [20, 18, 5, 100, "undefined"]) {
    assert.eq(h.eval(`${BT}.shuttles(${m},3)`), POLICE.map(r => r[0]), m + " m");
    assert.eq(policeAtT(h, 300.5, m), policeAtT(h, 300.5), m + " m");
    assert.eq(h.eval(`${BT}.shuttleTime(${m},5,3)`), 5.47);
  }
  assert.eq(h.eval(`[${BT}.courseFor(20,3),${BT}.courseFor(18,0),${BT}.courseFor(17.5,0),${BT}.courseFor(18,[8,0.5])]`), [15, 18, 20, 18]);
  // the other progressions are as they were
  assert.eq(h.eval(`${BT}.shuttles(15,0)`), h.eval(`${BT}.TESTS[15]`));
});

test("police test: 5.4 (35 shuttles, 525 m) at 215.71 s, and the end after level 17", async h => {
  const t54 = policeAt[4] + 4 * 5.47;
  assert.near(t54, 215.71, 1e-9, "7*6.826 + 8*6.429 + 8*6.075 + 8*5.752 + 4*5.47");
  assert.eq(policeAtT(h, t54 - 0.01), [5, 3, 34, false, 5, 3]);
  const at54 = policeAtT(h, t54 + 0.001);
  assert.eq(at54, [5, 4, 35, false, 5, 4], "5.4 at 215.71 s");
  assert.eq(at54[2] * 15, 525, "525 m");
  // the end: 17.14, 178 shuttles, 2670 m, at about 13:33
  const end = policeAt[17];
  assert.near(end, 813.193, 1e-6);
  assert.eq(policeAtT(h, end - 0.01), [17, 13, 177, false, 17, 13]);
  assert.eq(policeAtT(h, end + 0.01), [17, 14, 178, true, 17, 14]);
  assert.eq(policeAtT(h, 1e9), [17, 14, 178, true, 17, 14]);
  assert.near(h.eval(`${BT}.position(15,1e9,3).nextAt`), end, 1e-9);
});

test("police test: the result where it's stopped", async h => {
  // [seconds in, result, distance]
  for (const [t, l, s, d] of [[5, 0, 0, 0], [7, 1, 1, 15], [48.4, 2, 0, 105], [100, 3, 0, 225], [216, 5, 4, 525],
    [400, 9, 2, 1065], [600, 13, 6, 1785], [800, 17, 10, 2610]]) {
    startAgo(h, 15, t, { p: 3 });
    const res = h.eval(`${BT}.stop(false)`);
    assert.eq([res.m, res.p, res.l, res.s, res.d], [15, 3, l, s, d], t + " s in");
    assert.eq(hist(h)[0].p, 3);
  }
});

test("police test on the College's printed times (p 5): levels 1 to 5 its table's, the rest the recording's, 5.4 at 215.1 s", async h => {
  const printed = [6.9, 6.4, 6.1, 5.6, 5.5].concat(POLICE.slice(5).map(r => r[1]));
  assert.eq(h.eval(`${BT}.shuttles(18,5)`), POLICE.map(r => r[0]), "the same shuttles, on 15 m");
  assert.eq(h.eval(`[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17].map(function(l){return ${BT}.shuttleTime(20,l,5)})`), printed);
  assert.eq(h.eval(`[${BT}.courseFor(20,5),${BT}.isPolice(5),${BT}.isPolice(3),${BT}.isPolice(4)]`), [15, true, true, false]);
  const at = (t) => h.eval(`(function(b){var p=b.position(15,${t},5);return [p.level,p.shuttle,p.total,p.done]})(${BT})`);
  assert.eq(at(215.09), [5, 3, 34, false]);
  assert.eq(at(215.11), [5, 4, 35, false], "5.4 at 215.1 s (3:35)");
  assert.eq(at(1e9), [17, 14, 178, true]);
  startAgo(h, 15, 216, { p: 5 });
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.m, res.p, res.l, res.s, res.d], [15, 5, 5, 4, 525]);
});

test("police test: a full run on an 18 m setting, on 15 m by the table, ends 17.14 by itself", async h => {
  spyBuzz(h);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(18,{p:3})`);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.eq([st.m, st.p], [15, 3], "15 m whatever the course");
  assert(/^start,\d+,-?\d+,15,3$/.test(readFile(h, st.file).split("\n")[0]), "the start line: " + readFile(h, st.file).split("\n")[0]);
  let s = h.eval(`${BT}.status()`);
  assert.eq([s.m, s.p, s.level, s.shuttle, s.shuttles], [15, 3, 1, 0, 7]);
  assert.near(s.speed, 54 / 6.826, 1e-9);
  assert.near(s.dur, 6.826, 1e-9, "the shuttle's time from the table");
  const i = h.eval(`${BT}.info()`);
  assert.eq([i.m, i.p], [15, 3]);
  await h.wait(Math.round((policeAt[4] + 4 * 5.47) * 1000) + 100);
  s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.total, s.dist, s.shuttles], [5, 4, 35, 525, 9], "5.4 at 215.71 s");
  assert(h.eval(`${BT}.active()`));
  await h.wait(Math.round((policeAt[17] - policeAt[4] - 4 * 5.47) * 1000) + 2000);
  assert(!h.eval(`${BT}.active()`), "it ended after level 17");
  const res = hist(h)[0];
  assert.eq([res.m, res.p, res.l, res.s, res.d, res.dur], [15, 3, 17, 14, 2670, 813]);
  // the cues on the table's times: three at each level (and the start), one a shuttle
  const buzz = h.eval("BUZZ").map(([t, l]) => [t - t0, l]);
  const level = buzz.filter(b => b[1] == 250).map(b => b[0]);
  assert.eq(level.length, 17 * 3, "three buzzes at each of the 17 levels");
  for (let l = 1; l <= 17; l++) assert.near(level[(l - 1) * 3], policeAt[l - 1], 0.05, "level " + l);
  assert.eq(buzz.filter(b => b[1] == 300).length, 178 - 17, "a buzz for every other shuttle");
  // the log: every level, the end line
  const log = BeepLog.parse(readFile(h, res.f));
  assert.eq([...new Set(log.samples.map(x => x.level))], POLICE.map((_, i) => i + 1));
  assert.eq([log.course, log.end.level, log.end.shuttle, log.end.dist], [15, 17, 14, 2670]);
  assert.near(log.end.t, policeAt[17], 0.06);
});

// ---------- a start in the future: the countdown ----------

test("a start 3 s ahead: state and log at once, sensors on, a buzz a second, the level cue at 0", async h => {
  spyBuzz(h);
  const t0 = h.eval("getTime()");
  h.tx(`${BT}.start(20,{gps:true,start:Date.now()+3000})`);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json")');
  assert.near(st.start - t0, 3, 0.01, "starts in 3 s");
  assert(h.eval(`${BT}.active()`), "active in its countdown");
  assert.eq([h.eval("HRM_USERS"), h.eval("GPS_USERS")], [{ beeptest: 1 }, { beeptest: 1 }], "sensors on already");
  assert.near(h.eval(`${BT}.status().t`), -3, 0.01);
  assert.eq(readFile(h, st.file).split("\n").filter(l => l), [readFile(h, st.file).split("\n")[0]], "only the start line");
  assert(/^start,\d+,-?\d+,20,0$/.test(readFile(h, st.file).split("\n")[0]));
  h.tx('Bangle.emit("HRM",{bpm:190,confidence:90})'); // not counted: before the start
  await h.wait(2500);
  const s = h.eval(`${BT}.status()`);
  assert.eq([s.level, s.shuttle, s.dist, s.total], [1, 0, 0, 0], "at the start line");
  assert.near(s.t, -0.5, 0.01);
  assert.eq(readFile(h, st.file).split("\n").filter(l => /^\d/.test(l)), [], "no samples before 0");
  h.tx('Bangle.emit("HRM",{bpm:120,confidence:90})');
  await h.wait(10000);
  const buzz = h.eval("BUZZ").map(([t, l]) => [Math.round((t - st.start) * 100) / 100, l]);
  // (the emulator's timers fire up to 10 ms late)
  const count = buzz.filter(b => b[1] == 100).map(b => b[0]);
  assert.eq(count.length, 3, "a short buzz each second before: " + count);
  count.forEach((t, i) => assert.near(t, i - 3, 0.015, "countdown buzz " + i));
  assert.near(buzz.filter(b => b[1] == 250)[0][0], 0, 0.015, "the level cue at 0");
  assert.eq(buzz.filter(b => b[1] == 250).length, 3);
  assert.near(buzz.filter(b => b[1] == 300)[0][0], 9, 0.015, "the first shuttle 9 s after the start");
  const rows = readFile(h, st.file).split("\n").filter(l => /^-?\d/.test(l));
  assert.eq(rows[0].split(",")[0], "0.0", "the first sample at 0");
  assert(rows.every(r => +r.split(",")[0] >= 0), "none before 0");
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.max, res.avg, res.l, res.s], [120, 120, 1, 1], "the heart rate from the start on");
  assert.near(res.t / 1000, st.start, 0.001, "the result's time is the start");
});

test("cancel in the countdown: nothing saved, log gone, sensors off, no more buzzes", async h => {
  h.tx(`${BT}.start(20,{gps:true,start:Date.now()+3000})`);
  await h.wait(1500);
  spyBuzz(h);
  h.tx(`${BT}.cancel()`);
  await h.wait(5000);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.eval("BUZZ"), []);
  assert.eq(hist(h), []);
  assert.eq(h.eval(`require("Storage").list(/^beeptest\\.\\d+\\.csv/)`), []);
  assert.eq([h.eval("HRM_USERS"), h.eval("GPS_USERS")], [{}, {}]);
});

test("a test straight after another: no heart rate or GPS speed until the sensors give one", async h => {
  h.tx(`${BT}.start(18,{gps:true,start:Date.now()+3000})`);
  h.tx('Bangle.emit("HRM",{bpm:150,confidence:90});Bangle.emit("GPS",{fix:1,speed:9.1,lat:51.5,lon:-0.12})');
  await h.wait(500);
  assert.eq([h.eval(`${BT}.status().bpm`), h.eval(`${BT}.status().gpsSpeed`)], [150, 9.1]);
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(18,{gps:true,start:Date.now()+3000})`);
  const i = h.eval(`${BT}.info()`);
  assert.eq([i.bpm, i.gs], [0, null], "the last test's readings aren't this one's");
  h.tx('Bangle.emit("HRM",{bpm:152,confidence:90})');
  assert.eq(h.eval(`${BT}.info().bpm`), 152);
  h.tx(`${BT}.cancel()`);
});

test("stop before 0 is a cancel: no result", async h => {
  h.tx('global.EV=[];Bangle.on("beeptest",function(e){EV.push(e.type)})');
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  await h.wait(1000);
  assert.eq(h.eval(`${BT}.stop(false)`), null);
  await h.wait(10);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(hist(h), []);
  assert.eq(h.eval(`require("Storage").list(/^beeptest\\.\\d+\\.csv/)`), []);
  assert.eq(h.eval("EV"), ["start", "cancel"]);
});

test("an app change in the countdown: it carries on counting down, and starts at 0", async h => {
  h.tx(`${BT}.start(20,{start:Date.now()+5000})`);
  const t0 = h.eval('require("Storage").readJSON("beeptest.state.json").start');
  await h.wait(1500);
  await h.load(); // the clock: the boot file resumes it
  spyBuzz(h);
  assert(h.eval(`global.beepTest&&beepTest.active()`), "resumed");
  assert(h.eval(`${BT}.status().t`) < 0, "still counting down");
  assert.eq(h.eval("HRM_USERS"), { beeptest: 1 });
  await h.wait(12000);
  const buzz = h.eval("BUZZ").map(([t, l]) => [Math.round((t - t0) * 100) / 100, l]);
  const count = buzz.filter(b => b[1] == 100).map(b => b[0]);
  assert.eq(count.length, 3, "the rest of the countdown: " + count);
  count.forEach((t, i) => assert.near(t, i - 3, 0.015, "countdown buzz " + i));
  assert.near(buzz.filter(b => b[1] == 250)[0][0], 0, 0.015, "the level cue at 0");
  assert.eq(hist(h), [], "not closed off");
  const f = h.eval(`${BT}.status().f`);
  assert.eq(readFile(h, f).split("\n")[1].split(",")[0], "0.0", "samples from 0");
});

test("an app change just before 0: the start is cued on the other side, and logged at 0", async h => {
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  await h.wait(2950);
  await h.load(); // the start goes by while it loads
  assert(h.eval(`${BT}.status().t`) > 0, "started meanwhile");
  assert(h.eval(`${BT}.active()`), "running");
  const f = h.eval(`${BT}.status().f`);
  const rows = readFile(h, f).split("\n").filter(l => /^\d/.test(l));
  assert.eq(rows[0].split(",").slice(0, 1), ["0.0"], "a sample at 0");
  spyBuzz(h);
  await h.wait(9500);
  assert.eq(h.eval("BUZZ.filter(function(b){return b[1]==300}).length"), 1, "the first shuttle cued");
});

test("watch off through the end of a countdown: no test is left to find", async h => {
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  await h.wait(1000);
  await h.load();
  switchedOff(h, 60);
  await h.load();
  assert(!h.eval(`global.beepTest&&beepTest.active()`), "not resumed");
  assert.eq(hist(h), [], "nothing saved");
});

test("the clock set in the countdown doesn't move the start", async h => {
  h.tx('global.OFF=0;(function(g){global.getTime=function(){return g()+OFF}})(getTime);global.setTime=function(t){OFF+=t-getTime()}');
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  spyBuzz(h);
  await h.wait(1000);
  h.tx("setTime(getTime()+3600)");
  assert.near(h.eval(`${BT}.status().t`), -2, 0.01, "still 2 s to go");
  await h.wait(2000);
  assert.near(h.eval(`${BT}.status().t`), 0, 0.01);
  await h.wait(1000);
  assert.eq(h.eval("BUZZ.filter(function(b){return b[1]==250}).length"), 3, "started on time");
  assert.eq(h.eval("BUZZ.filter(function(b){return b[1]==100}).length"), 2, "the rest of the countdown");
  h.tx(`${BT}.cancel()`);
});

test("the first countdown buzz plays even when setting up the test took some time", async h => {
  // The real watch takes several ms to write the state and the log before
  // the countdown is scheduled; the emulator's clock stands still meanwhile,
  // so move it on by hand inside each write.
  h.tx('global.OFF=0;(function(g){global.getTime=function(){return g()+OFF}})(getTime);' +
    '(function(S){var w=S.writeJSON;S.writeJSON=function(a,b){OFF+=0.005;return w.call(S,a,b)}})(require("Storage"))');
  spyBuzz(h);
  h.tx(`${BT}.start(20,{start:(getTime()+3)*1000})`);
  const t0 = h.eval('require("Storage").readJSON("beeptest.state.json").start');
  await h.wait(3500);
  const buzz = h.eval("BUZZ").map(([t, l]) => [Math.round((t - t0) * 100) / 100, l]);
  const count = buzz.filter(b => b[1] == 100).map(b => b[0]);
  assert.eq(count.length, 3, "a buzz on each of the 3 seconds before: " + count);
  assert.near(count[0], -3, 0.05, "the first at once");
  assert.near(count[1], -2, 0.015);
  assert.near(buzz.filter(b => b[1] == 250)[0][0], 0, 0.015, "the level cue at 0");
  h.tx(`${BT}.cancel()`);
});

test("a test cancelled and started again within the second gets a name of its own", async h => {
  h.tx(`${BT}.start(20,{start:(Math.floor(getTime())+3.1)*1000})`);
  const f1 = h.eval(`${BT}.status().f`);
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{start:(Math.floor(getTime())+3.6)*1000})`);
  const f2 = h.eval(`${BT}.status().f`);
  assert(f1 != f2, "two names: " + f1 + " " + f2);
  assert(/^beeptest\.\d+\.csv$/.test(f2), f2);
  // An app change in between: the boot file's resume knows the name too.
  await h.load();
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{start:(Math.floor(getTime())+3.8)*1000})`);
  const f3 = h.eval(`${BT}.status().f`);
  assert(f3 != f2 && f3 != f1, "a third: " + f3);
  h.tx(`${BT}.cancel()`);
});

test("an app change in the countdown, then a restart without one well after 0: it carries on", async h => {
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  await h.wait(1000);
  await h.load(); // the kill handler saves alive < 0
  await h.wait(60000);
  switchedOff(h, 5);
  await h.load();
  assert(h.eval(`global.beepTest&&beepTest.active()`), "resumed");
  assert.eq(hist(h), []);
  const f = h.eval(`${BT}.status().f`);
  const ts = readFile(h, f).split("\n").filter(l => /^\d/.test(l)).map(l => +l.split(",")[0]);
  assert(ts.length >= 55, "the log kept: " + ts.length);
  for (let i = 1; i < ts.length; i++) assert(ts[i] >= ts[i - 1], "in time order: " + ts.slice(i - 2, i + 1));
  h.tx(`${BT}.cancel()`);
});

test("an app change in the countdown, then the watch off for a minute well after 0: saved where the log stops", async h => {
  h.tx(`${BT}.start(20,{start:Date.now()+3000})`);
  await h.wait(1000);
  await h.load();
  await h.wait(58000);
  switchedOff(h, 60);
  await h.load();
  assert(!h.eval(`global.beepTest&&beepTest.active()`), "closed off");
  const r = hist(h)[0];
  assert(r, "a result, not a cancel");
  assert.eq([r.l, r.s], [1, 6], "where the log stops");
});
