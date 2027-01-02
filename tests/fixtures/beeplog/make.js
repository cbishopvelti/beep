/* Makes the beeplog.js fixtures the phone app's tests compare against
   (android/tests/beeplog.rs): for each log below, <name>.log is the log as
   the watch writes it, and <name>.tcx, <name>.min50.tcx (minConfidence 50)
   and <name>.csv are what beeplog.js makes of it. expected.json has each
   log's resultText and fileBase, and the error beeplog.js throws where it
   throws (then there's no file for it). For the logs in EDITED, it also
   has "edited": a score corrected on the phone ({l, s, d}, the history
   entry's el, es and ed), the resultText that gives and its TCX,
   <name>.edited.tcx (only the notes differ).

   It also writes tests/fixtures/tables.json, lib.js's tables (position
   and result) over every shuttle of a set of courses and speed
   progressions, presets (the UK police test's table too), custom speeds
   and custom tables (android/tests/tables.rs holds src/tables.rs to it),
   and tests/fixtures/table-strings.json, which table strings are valid
   and what lib.js makes of them (both sides' tests hold to it).

   Run: node tests/fixtures/beeplog/make.js
   Run it again after a change to beeplog.js or lib.js's tables, then the
   phone app's tests (cd android && cargo test --test beeplog --test
   tables): the port must keep up. */
const fs = require("fs");
const path = require("path");
const BeepLog = require("../../../beeplog.js");
const { TABLES } = require("../../helpers.js");

const DIR = __dirname;
const lib = fs.readFileSync(path.join(DIR, "../../../lib.js"), "utf8");
const T = new Function(lib.slice(lib.indexOf("/*TABLES_START*/"), lib.indexOf("/*TABLES_END*/")) +
  "return { position: position, result: result, PROGS: PROGS, POLICE: POLICE, progText: progText, prog: prog, " +
  "speed: speed, shuttles: shuttles, shuttleTime: shuttleTime, table: table };")();

// The same numbers every run (mulberry32).
function rng(seed) {
  return function () {
    seed |= 0; seed = seed + 0x6D2B79F5 | 0;
    var t = Math.imul(seed ^ seed >>> 15, 1 | seed);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
    return ((t ^ t >>> 14) >>> 0) / 4294967296;
  };
}

function fmtNum(v, dp) { return isNaN(v) ? "" : v.toFixed(dp); }

/* A test's log as lib.js writes it: a sample a second for `dur` s on an
   m metre course, the heart rate climbing, then the end line. With o.p,
   the start line has the fifth field a watch with the Speeds setting
   writes (the progression), which beeplog.js ignores. With o.prog (a
   progression as lib.js has it: 1, or custom [8.5, 0.25]), the samples
   are on its tables and the start line has it as lib.js writes it. */
function test(o) {
  var r = rng(o.seed || 1), s = "start," + o.start + "," + (o.tz || 0) + "," + o.m +
    (o.prog !== undefined ? "," + T.progText(o.prog) : o.p !== undefined ? "," + o.p : "") + "\n";
  var hrMax = 0, hrSum = 0, hrN = 0, p, t;
  for (t = 0; t <= o.dur; t += 1) {
    if (o.clockAt && t == o.clockAt) s += "clock," + o.clock.toFixed(3) + "\n";
    p = T.position(o.m, t, o.prog);
    var f = (t - p.shuttleStart) / (p.nextAt - p.shuttleStart);
    if (!(f > 0)) f = 0;
    if (f > 1) f = 1;
    if (o.intervals) f = -p.total; // (no distance)
    var bpm = Math.round(90 + t * 0.4 + r() * 6), conf = t < 4 ? Math.round(r() * 40) : Math.round(60 + r() * 40);
    if (o.lowConf && t % 7 == 3) conf = Math.round(r() * 49);
    if (t % 11 == 5) bpm = 0;
    if (bpm > 0) { hrSum += bpm; hrN++; if (bpm > hrMax) hrMax = bpm; }
    s += t.toFixed(1) + "," + bpm + "," + conf + "," + p.level + "," + p.shuttle + "," + ((p.total + f) * o.m).toFixed(1);
    if (o.gps) {
      var fix = t % 9 != 4;
      s += "," + fmtNum(fix ? 9 + r() * 4 : NaN, 1) + "," + fmtNum(fix ? 51.5 + r() / 1000 : NaN, 6) + "," +
        fmtNum(fix ? -0.12 - r() / 1000 : NaN, 6);
    }
    s += "\n";
  }
  if (o.after) for (var a = 1; a <= o.after; a++) s += (o.dur + a).toFixed(1) + ",150,90,9,9,9999.0\n";
  if (!o.unfinished) {
    p = T.position(o.m, o.dur, o.prog);
    var res = T.result(o.m, p, o.prog);
    s += "end," + o.dur.toFixed(1) + "," + res.l + "," + res.s + "," + (o.intervals ? 0 : p.total * o.m) + "," + hrMax + "," +
      (hrN ? Math.round(hrSum / hrN) : 0) + "\n";
  }
  return s;
}

/* Numbers of every kind in every field, written as String() writes them so
   they read back exactly: what the port's number formatting is held to. */
function numbers() {
  var r = rng(7), s = "start,1781344800000.25,-330,15\n", t = 0;
  var odd = [0.05, 0.25, 1.005, 1.45, 2.5, 0.125, 1e-7, 1.5e-7, 123456789.123456, 1e21, 2e21, 5e-324,
    0.1 + 0.2, 72.5, 73.5, -0.5, -1.25, 999999999999999900000, 4.35, 9.005, 0.045, 1 / 3, 2 / 3];
  function any() {
    var k = r();
    if (k < 0.25) return odd[Math.floor(r() * odd.length)];
    if (k < 0.5) return Math.round(r() * 2000) / 10;
    if (k < 0.75) return r() * Math.pow(10, Math.floor(r() * 12) - 4);
    return (r() - 0.3) * 400;
  }
  for (var i = 0; i < 300; i++) {
    t += Math.round(r() * 1500) / 1000;
    var level = 1 + Math.floor(i / 40);
    s += [t, any(), Math.round(r() * 100), level, i % 9, any(), r() < 0.2 ? "" : any(), r() < 0.2 ? "" : any(),
      r() < 0.2 ? "" : any()].join(",") + "\n";
  }
  return s;
}

const LOGS = {
  // A 20 m test, no GPS, in UTC+1.
  nogps: test({ start: 1781344800000, tz: -60, m: 20, dur: 200, seed: 1 }),
  // A 15 m test with GPS speed, some seconds without a fix.
  gps: test({ start: 1781258400000, tz: 0, m: 15, dur: 130, gps: true, seed: 2 }),
  // The watch's clock set an hour and a bit forward 40 s in (UTC-5).
  clock: test({ start: 1781172000000, tz: 300, m: 20, dur: 90, clockAt: 40, clock: 3600.25, seed: 3 }),
  // The watch went on logging while its menu was open: samples after the end.
  "after-end": test({ start: 1781085600000, tz: -60, m: 20, dur: 70, after: 5, seed: 4 }),
  // A start line with the speed progression after the course (a watch with
  // the Speeds setting): the same files as without it. (The samples are on
  // the standard tables; what's checked is that the field changes nothing.)
  speeds: test({ start: 1781431200000, tz: -60, m: 20, p: 2, dur: 100, seed: 8 }),
  // A test on an 18 m course with custom speeds (8.5 km/h, then 0.25 more a
  // level), as from 0.0.7: the start line's fifth field is "8.5+0.25", and
  // the samples are on that course and those speeds' tables.
  custom: test({ start: 1781517600000, tz: -60, m: 18, prog: [8.5, 0.25], dur: 150, gps: true, seed: 9 }),
  // A whole UK police 15 m test (progression 3, as from 0.0.8: the start
  // line's fifth field is "3"), to its end after level 17 (17.14), on its
  // own table.
  police: test({ start: 1781604000000, tz: -60, m: 15, prog: 3, dur: 814, seed: 10 }),
  // A 20 m test on 8.5, 9.0, 9.5... (progression 4, as from 0.0.9: the
  // start line's fifth field is "4"), on its tables (8 shuttles in level 1).
  speeds4: test({ start: 1781690400000, tz: 0, m: 20, prog: 4, dur: 130, seed: 11 }),
  // A test on an 18 m course on a custom table (21 levels of uneven
  // shuttles, as from 0.0.10: the start line's fifth field is the table's
  // string), on its levels: level 2 is one shuttle, level 4 twelve.
  table: test({ start: 1781776800000, tz: -60, m: 18, prog: TABLES.T21, dur: 200, gps: true, seed: 12 }),
  // Alternating levels on the standard 20 m test (as from 0.0.27: the start
  // line's fifth field is "a2x50:0"), stopped in the step back to level 2
  // after level 4: a lap for each time a level is run, scoring 5.0.
  alternating: test({ start: 1781863200000, tz: -60, m: 20, prog: "a2x50:0", dur: 350, seed: 13 }),
  // Interval training (as from 0.0.37: the start line's fifth field is
  // "i2x60x45"), stopped in the hard part of a third interval past the two
  // planned: a lap for each hard part and each recovery, and no distance.
  intervals: test({ start: 1781949600000, tz: -60, m: 20, prog: "i2x60x45", intervals: true, dur: 230, seed: 14 }),
  // The same with a warm-up before the first (level 0), a lap of its own.
  warmup: test({ start: 1782036000000, tz: -60, m: 20, prog: "i2x60x45x75", intervals: true, dur: 200, seed: 15 }),
  // The watch stopped before it wrote the end (no result).
  unfinished: test({ start: 1781000000000, tz: -120, m: 15, dur: 45, unfinished: true, seed: 5 }),
  // Readings below 50% confidence, which min50 leaves out.
  lowconf: test({ start: 1780900000000, tz: 0, m: 20, dur: 80, lowConf: true, seed: 6 }),
  // Only the start: no samples, which TCX can't have.
  empty: "start,1781344800000,-60,20\n",
  // Fields as +s reads them, out of order samples, CRLF, junk lines, NaN
  // levels, a negative clock, and a half-hour time zone.
  odd: "start, 1781344800000 ,-330.5,0x0f\r\n" +
    "hello world\r\n" +
    "\r\n" +
    "2.0,0x48,1e2,1,0,1.25\r\n" +
    "1.0,72.5,50,1,0,0.25\r\n" +
    "1.0,73.5,49,1,0,0.35, 9 ,,\r\n" +
    "3,abc,90,abc,0,2.5\r\n" +
    "4,80,90,abc,0,3.45,12.6,51.5,\r\n" +
    "5,Infinity,90,2,1,-0.04,1e21,51.5,-0.1\r\n" +
    "clock,-1.5\r\n" +
    "6,  ,  ,2,1,\t\r\n" +
    "7,81,90,2,1,7.005,4.35,51.50000000000001,-0.12345678901234567,extra\r\n" +
    "7.000,82,90,3,0,8\r\n" +
    "x,1,2,3,4,5\r\n" +
    ",1,2,3,4,5\r\n" +
    "end,7,3,0,8\r\n",
  // A start a Date can't hold: beeplog.js throws.
  "invalid-start": "start,abc,0,20\n0.0,100,90,1,0,0.0\nend,0,0,0,0,100,100\n",
  // A time past a Date's range in the samples, after good ones.
  "too-late": "start,8639999999990000,0,20\n0.0,100,90,1,0,0.0\n5.0,101,90,1,0,10.0\n20.0,102,90,1,1,20.0\n",
  // No start line at all, and years past 9999.
  "no-start": "0,100,90,1,0,0\n1,100,90,1,0,1\n",
  "far-future": "start,253402300799000,-60,20\n0,100,90,1,0,0\n2,100,90,1,0,5\n",
  "before-1970": "start,-62198755200500,0,20\n0,100,90,1,0,0\n0.5,100,90,2,0,5\n",
  // An end at NaN leaves no samples.
  "nan-end": "start,1781344800000,0,20\n0,100,90,1,0,0\nend,x,1,2,3,4,5\n",
  numbers: numbers()
};

/* Scores corrected on the phone for some of the logs: a finished test
   (nogps, recorded 4.1, edited up to 5.2), the police test (recorded
   17.14, its top, edited down to 11.4) and one with no end line
   (unfinished, edited to 2.3, 12 shuttles of 15 m). */
const EDITED = {
  nogps: { l: 5, s: 2, d: 680 },
  police: { l: 11, s: 4, d: 1410 },
  unfinished: { l: 2, s: 3, d: 180 }
};

function attempt(f) {
  try { return { value: f() }; } catch (e) { return { error: e.message }; }
}

const expected = {};
for (const name of Object.keys(LOGS)) {
  const text = LOGS[name];
  fs.writeFileSync(path.join(DIR, name + ".log"), text);
  const log = BeepLog.parse(text);
  const e = { resultText: BeepLog.resultText(log) };
  const base = attempt(() => BeepLog.fileBase(log));
  e.fileBase = base.error === undefined ? base.value : { error: base.error };
  for (const [key, file, f] of [
    ["tcx", name + ".tcx", () => BeepLog.toTCX(log)],
    ["tcx50", name + ".min50.tcx", () => BeepLog.toTCX(log, { minConfidence: 50 })],
    ["csv", name + ".csv", () => BeepLog.toCSV(log)]
  ]) {
    const out = attempt(f);
    const p = path.join(DIR, file);
    if (out.error !== undefined) {
      e[key] = { error: out.error };
      if (fs.existsSync(p)) fs.unlinkSync(p);
    } else {
      e[key] = file;
      fs.writeFileSync(p, out.value);
    }
  }
  if (EDITED[name]) {
    const res = EDITED[name], file = name + ".edited.tcx";
    e.edited = { result: res, resultText: BeepLog.resultText(log, res), tcx: file };
    fs.writeFileSync(path.join(DIR, file), BeepLog.toTCX(log, { result: res }));
  }
  expected[name] = e;
}
fs.writeFileSync(path.join(DIR, "expected.json"), JSON.stringify(expected, null, 1) + "\n");
console.log(`wrote ${Object.keys(LOGS).length} logs and what beeplog.js makes of them in ${path.relative(process.cwd(), DIR) || "."}`);

/* lib.js's tables: for each course and speed progression, the position at
   the start of every shuttle and past the end, and the result there. A
   row is [t, level, shuttle, total, shuttleStart, nextAt, done, result
   level, result shuttle]. A table's p is the progression as JSON has it:
   a preset's index, a custom [start, inc] or a custom table's string. The
   courses and progressions: 20 and 15 m on each preset of speeds (no table
   but the standard speeds', so the rule for the others); 18 m on 8.5, 9.0,
   9.5... (4); other courses on the standard speeds; custom speeds on 20,
   15 and 18 m; the police test (3, its own table, always 15 m) on 15 m,
   and set to 20 m, which is the same test; custom tables (tests/helpers.js
   TABLES: 3 levels, 21 levels with uneven shuttles from 1 to 99 and speeds
   with 2 decimals, one level, and the short one) on 20 and 18 m, the short
   one on 10 m. */
const CASES = [];
for (const m of [20, 15]) T.PROGS.forEach((s, i) => { if (s) CASES.push([m, i]); });
CASES.push([18, 4]);
for (const m of [15, 20]) CASES.push([m, T.POLICE]);
for (const m of [10, 18, 25, 40]) CASES.push([m, 0]);
for (const m of [20, 15, 18])
  for (const prog of [[8, 0.5], [8.5, 0.25], [6, 1], [10, 0]]) CASES.push([m, prog]);
for (const t of [TABLES.T3, TABLES.T21, TABLES.T1])
  for (const m of [20, 18]) CASES.push([m, t]);
CASES.push([10, TABLES.SHORT]);
// speeds on both edges, off the 0.5 grid, and ones with no exact double
CASES.push([20, "t8.25x1;10x2"], [20, "t3.01x1;24.99x2"], [15, "t9.1x8;9.2x8;9.3x8"], [5, "t25x99"]);
// alternating levels: on the standard speeds, the police test, custom speeds
// and tables, back 1 to 20 levels for 1 to 200% of the level
CASES.push([20, "a2x50:0"], [15, "a2x50:0"], [20, "a2x50:3"], [15, "a3x33:5"], [18, "a3x40:8.5+0.25"], [20, "a1x100:4"],
  [20, "a20x1:0"], [20, "a2x50:" + TABLES.T3], [18, "a4x75:" + TABLES.T21], [20, "a2x50:" + TABLES.T1],
  [20, "a2x200:0"], [15, "a3x150:3"]);
// intervals: the usual, the ones from 0:30, the longest, and whatever the course
CASES.push([20, "i4x240x180"], [15, "i4x480x180"], [20, "i20x30x30"], [20, "i6x1200x600"], [20, "i1x90x30"], [20, "i4x240x180x600"], [20, "i1x30x30x1800"]);
const tables = [];
for (const [m, prog] of CASES) {
  const rows = [];
  const row = t => {
    const p = T.position(m, t, prog), r = T.result(m, p, prog);
    rows.push([t, p.level, p.shuttle, p.total, p.shuttleStart, p.nextAt, p.done ? 1 : 0, r.l, r.s]);
    return p;
  };
  for (let t = 0, p; !(p = row(t)).done; t = p.nextAt);
  row(1e9);
  tables.push({ m: m, p: prog, rows: rows });
}
fs.writeFileSync(path.join(DIR, "../tables.json"),
  "[\n" + tables.map(g => JSON.stringify({ m: g.m, p: g.p, rows: [] }).replace("[]}", "[\n" +
    g.rows.map(r => JSON.stringify(r)).join(",\n") + "\n]}")).join(",\n") + "\n]\n");
console.log(`wrote ${tables.length} tables (course and progression) in ${path.relative(process.cwd(), path.join(DIR, ".."))}/tables.json`);

/* tests/fixtures/table-strings.json: which table strings lib.js takes,
   for the watch (tests/engine.test.js checks the emulator takes the same)
   and the phone (android/tests/tables.rs) to agree on, one by one. Each
   valid one has its levels: [km/h in hundredths, shuttles, seconds a
   shuttle on 20 m and on 18 m, when the level ends on 20 m], the numbers
   as String() writes them. "made" is the table the phone makes of custom
   speeds [start, inc] on m metres when one of their levels is first
   edited: exactly the levels shown (each speed to 2 decimals, its
   shuttles), up to the first one past 25 km/h, which no table can have. */
const STRINGS = [
  "t8.5x7", "t3x1", "t25x99", "t24.99x99", "t3.01x1", "t8.55x7", "t8.05x7", "t3.26x7", "t8x1;14.65x7",
  "t12.75x10;13x10", "t8.5x7;9x8;9.5x8;10x9", "t10x10", "t8.25x7;8.75x12;9.01x8", "t12x5;11.5x6",
  "t8.25x1;10x2", "t3.01x1;24.99x2", "t9.1x8;9.2x8;9.3x8", TABLES.T3, TABLES.T21, TABLES.T1, TABLES.SHORT,
  "t" + new Array(21).fill("24.99x99").join(";"), "t" + new Array(21).fill("9x8").join(";"),
  // refused
  "t" + new Array(22).fill("9x8").join(";"), "t" + new Array(22).fill("24.99x99").join(";"),
  "t2.99x7", "t25.01x7", "t0x7", "t8.5x0", "t8.5x100", "t8.5x1.5", "t8.5x-1",
  "t8.5x7;", "t;8.5x7", "t;", "t8.5x7;;9x8", "t8.5x7;9x8;", "t",
  "t8.50x7", "t9.0x8", "t25.00x1", "t3.10x1", "t08.5x7", "t03x1", "t8.5x7.0", "t8.5x07", "t8.5x+7", "t8.505x7",
  "t8.123x7", "t2.999x1", "t24.999x1", "t1e1x7", "t0.85e1x7", "t8.5x7e0", "t8.5x1e1", "t+8.5x7", "t-8.5x7", "t-0x7",
  "t8,5x7", "t8.5x7 ", " t8.5x7", "t 8.5x7", "t8.5 x7", "t8.5x 7", "t\t8.5x7", "t8.5x7\n", "t8.5X7", "T8.5x7",
  "8.5x7", "t8.5", "t8.5;9", "tx7", "t8.5x", "t8.5x7x1", "t8.x7", "t.5x7", "t0x10x7", "t0b11x7", "t8.5x0b111",
  "tInfinityx7", "tinfx7", "tNaNx7", "t8.5xNaN", "t8.5x7;2x7", "t8.5x7;9x100", "",
  "t" + new Array(300).fill("9x8").join(";")
];
// Alternating levels' strings, and whether lib.js takes each.
const ALTS = [
  "a2x50:0", "a1x1:5", "a20x100:3", "a2x101:0", "a20x200:0", "a20x200:8.5+0.25", "a2x50:8.5+0.25", "a10x5:10+0", "a2x50:" + TABLES.T21, "a2x50:t8.5x7",
  // refused
  "a0x50:0", "a21x50:0", "a2x0:0", "a2x201:0", "a2x999:0", "a20x1000:0", "a2.5x50:0", "a2x50.5:0", "a02x50:0", "a2x050:0", "a+2x50:0", "a-2x50:0",
  "a2x50:", "a2x50", "a2x50:6", "a2x50:00", "a2x50: 0", "a2x50:0 ", " a2x50:0", "a2x50:-1", "a2x50:0.5", "a2x50:NaN",
  "a2x50:2+", "a2x50:+2", "a2x50:2+1", "a2x50:8.50+0.25", "a2x50:8.5+0.25+1", "a2x50:t8.50x7", "a2x50:t",
  "a2x50:a2x50:0", "a2:0", "ax50:0", "a2x:0", "a2x50x1:0", "A2x50:0", "a2X50:0", "a", "a:", "a:0", "a1e1x50:0"
].map(p => ({ p: p, ok: T.prog(p) === p }));
// Intervals' strings, and whether lib.js takes each.
const IVS = [
  "i4x240x180", "i1x30x30", "i20x30x30", "i20x360x180", "i6x1200x600", "i4x480x180", "i3x61x45", "i4x240x180x600", "i4x240x180x60", "i1x1200x600x1800", "i5x1200x600x1800", "i2x60x45x61",
  // refused
  "i0x240x180", "i21x30x30", "i4x29x180", "i4x1201x180", "i4x240x29", "i4x240x601", "i20x361x180", "i7x1200x600",
  "i4x240", "i4x240x180x1", "i4x240x180x0", "i4x240x180x59", "i4x240x180x1801", "i4x240x180x060", "i4x240x180x600x60", "i6x1200x600x60", "i4x240x180x", "i4", "i", "i4x240x", "ix240x180", "i4x240.5x180", "i4x0240x180", "i04x240x180", "i+4x240x180",
  "i4x24e1x180", "i4X240x180", "I4x240x180", "i4x240x180 ", " i4x240x180", "i 4x240x180", "iNaNx240x180", "a2x50:i4x240x180"
].map(p => ({ p: p, ok: T.prog(p) === p }));
const ends = (m, p) => T.table(m, p).at.slice(1);
const strings = STRINGS.map(p => {
  const ok = T.prog(p) === p;
  if (!ok) return { p: p, ok: false };
  const n = T.shuttles(20, p), at = ends(20, p);
  return { p: p, ok: true, levels: n.map((c, i) => [Math.round(T.speed(i + 1, p) * 100), c,
    String(T.shuttleTime(20, i + 1, p)), String(T.shuttleTime(18, i + 1, p)), String(at[i])]) };
});
const made = [[18, [8.5, 0.25]], [20, [8, 0.5]], [15, [6, 1]], [20, [10, 0]], [20, [8.5, 0.5]], [20, [4, 2]],
  [40, [14, 0.75]], [5, [4, 0.25]]].map(([m, c]) => {
  const n = T.shuttles(m, c), lv = [];
  for (let l = 1; l <= n.length; l++) {
    const v = Math.round(T.speed(l, c) * 100) / 100;
    if (!(v >= 3 && v <= 25)) break;
    lv.push(v + "x" + Math.min(n[l - 1], 99));
  }
  return { m: m, from: c, p: "t" + lv.join(";") };
});
fs.writeFileSync(path.join(DIR, "../table-strings.json"), "{\"strings\": [\n" +
  strings.map(c => JSON.stringify(c)).join(",\n") + "\n],\n\"made\": [\n" +
  made.map(c => JSON.stringify(c)).join(",\n") + "\n],\n\"alts\": [\n" +
  ALTS.map(c => JSON.stringify(c)).join(",\n") + "\n],\n\"intervals\": [\n" +
  IVS.map(c => JSON.stringify(c)).join(",\n") + "\n]}\n");
console.log(`wrote ${strings.length} table strings (${strings.filter(c => c.ok).length} valid) and ${made.length} ` +
  `tables made of custom speeds in ${path.relative(process.cwd(), path.join(DIR, ".."))}/table-strings.json`);
