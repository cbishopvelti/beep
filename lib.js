// Beep Test engine, stored on the watch as module "beeptest".
// The schedule is a pure function of time since the start, so a test keeps
// running across app changes: the boot file resumes it from beeptest.state.json
// whenever any app (e.g. the clock) loads.

var S = require("Storage");
var STATE = "beeptest.state.json";
var HISTORY = "beeptest.json";

/*TABLES_START*/
// Speed progressions (km/h at level 1, then level 2; +0.5 a level after that):
//   0: 8.0, 9.0, 9.5... the standard 20m beep test (UK/Ramsbottom, FitnessGram PACER)
//   1: 8.0, 8.5, 9.0... Leger & Lambert's original (1982)
//   2: 8.5, 9.5, 10.0...
//   3: the UK police 15m test (POLICE): a table of its own, always 15m
//   4: 8.5, 9.0, 9.5...
//   5: the UK police 15m test on the College's printed times (POLICE_DOC)
// or a custom one, [start, inc]: start km/h at level 1, inc more each level,
// or a custom table, "t8.5x7;9x8": each level's km/h and shuttles (parseT),
// or alternating levels on any of those, "a2x50:0" (parseA),
// or interval training, which has no speeds: "i4x240x180" (parseI).
// Each level lasts about a minute, so shorter courses need more shuttles per level.
// A preset keeps its index for good (results, logs and the phone have it):
// a new one goes on the end, and PROGS.length is how many there are.
var PROGS = [[8, 9], [8, 8.5], [8.5, 9.5], 0, [8.5, 9], 0];
var LEVELS = 21, POLICE = 3, POLICE_DOC = 5;
// Shuttles per level for progression 0; the others are worked out from the speeds
var TESTS = {
  // Standard 20m multistage fitness test (Leger / UK beep test)
  20: [7,8,8,9,9,10,10,11,11,11,12,12,13,13,13,14,14,15,15,16,16],
  // 15m version, FitnessGram 15m PACER lap counts
  15: [9,10,11,12,12,13,13,14,14,15,15,16,17,17,18,18,19,19,20,20,21]
};
// The UK police 15m test, levels 1 to 17: shuttles (n) and seconds a
// shuttle (s), timed from the College of Policing's own recording
// (assets.college.police.uk, "JRFT MSSR test_01.mp3"): each level's time
// between the double beeps around it, over its shuttles. 5.4 (35 shuttles,
// 525m, 3:36) is the standard for officers. The College's printed
// table (levels 1 to 5: 6.9, 6.4, 6.1, 5.6, 5.5) rounds these, and its 5.6
// for level 4 is the recording's 5.75. The one place on the watch: make the
// fixtures again after a change (tests/fixtures/beeplog/make.js).
var POLICE_T = {
  n: [7, 8, 8, 8, 9, 9, 10, 10, 10, 11, 11, 12, 12, 13, 13, 13, 14],
  s: [6.826, 6.429, 6.075, 5.752, 5.47, 5.213, 4.976, 4.757, 4.561, 4.377, 4.21, 4.049, 3.907, 3.777, 3.648, 3.534, 3.42]
};
// The same test on the College's printed times (POLICE_DOC, preset 5): its
// table for levels 1 to 5 (Implementation guidance for fitness testing,
// August 2021, page 9), which goes no further, then the recording's.
var POLICE_DT = {
  n: POLICE_T.n,
  s: [6.9, 6.4, 6.1, 5.6, 5.5].concat(POLICE_T.s.slice(5))
};
// The police test's table for progression p (either timing), or undefined
function polT(p) { p = base(p); return p === POLICE ? POLICE_T : p === POLICE_DOC ? POLICE_DT : undefined; }
// A custom table (made on the phone): "t", then 1 to 21 levels joined
// with ";", each <km/h>x<shuttles>, km/h 3 to 25 with at most 2 decimals
// and shuttles 1 to 99, numbers as String() writes them ("t8.5x7;9x8").
// It is valid only in that form: it must print back to itself. Kept as
// the string everywhere (settings, history, the running test's state);
// the last one parsed is kept here, so a running test parses its own once
// (but not with once: a table that isn't the running test's, counts()).
// (Espruino's +"3.26" can be a bit off: the speed is Math.round(x * 100)
// / 100, the same double the phone has.)
var TMAX = 21, tab1;
function parseT(p, once) {
  if (tab1 && tab1.k === p) return tab1;
  if (typeof p != "string" || p[0] != "t" || p.length > 200) return;
  var a = p.slice(1).split(";"), v = [], n = [], i, x, s, c;
  if (a.length > TMAX) return;
  for (i = 0; i < a.length; i++) {
    x = a[i].split("x");
    s = Math.round(+x[0] * 100) / 100;
    c = +x[1];
    if (x.length != 2 || !(s >= 3 && s <= 25 && c >= 1 && c <= 99 && c == Math.floor(c)) || s + "x" + c != a[i]) return;
    v.push(s);
    n.push(c);
  }
  x = { k: p, v: v, n: n };
  if (!once) tab1 = x;
  return x;
}
// Alternating levels (0.0.27): after each new level from 2 up but the last,
// back to the level b below it (never below level 1) for c percent of that
// level's shuttles (to the nearest, a half up, 1 at the least), then on to
// the next new one: with b 2, levels 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4...
// Its progression is a string, "a<b>x<c>:" then the speeds' own as text
// (progText), "a2x50:0", "a3x40:8.5+0.25", "a2x50:t8.5x7;9x8": b a whole
// number 1 to 20, c 1 to ALTMAX (to 100 before 0.0.32). As a table, valid only as it prints. The last
// parsed is kept (as tab1, and once the same).
var ALT = "2x100", ALTMAX = 200, alt1; // b and c until the phone sets them
function parseA(p, once) {
  if (alt1 && alt1.k === p) return alt1;
  if (typeof p != "string" || p[0] != "a") return;
  // (lengths first: too long a number is an error on the watch)
  var i = p.indexOf(":"), a, b, c, q = p.slice(i + 1);
  if (i < 0 || i > 7 || q[0] != "t" && q.length > 20) return;
  a = p.slice(1, i).split("x");
  b = +a[0];
  c = +a[1];
  if (!(b >= 1 && b <= 20 && c >= 1 && c <= ALTMAX && b == Math.floor(b) && c == Math.floor(c))) return;
  if (q[0] == "t") q = parseT(q, once) && q;
  else q = prog(q.indexOf("+") > 0 ? q.split("+").map(function (x) { return +x; }) : +q);
  if (q === undefined || "a" + b + "x" + c + ":" + progText(q) != p) return;
  a = { k: p, b: b, c: c, p: q };
  if (!once) alt1 = a;
  return a;
}
// Interval training (0.0.37): "i<n>x<w>x<r>", n intervals planned (1 to 20) of
// w seconds hard (30 to 1200) and r of recovery after each (30 to 600), and
// with a warm-up before the first "x<W>" more, its seconds (60 to 1800), at
// most IVMAX in all, "i4x240x180x600". There are no speeds and no course: an
// interval is a level, and its hard part and its recovery are its two
// shuttles (0 and 1), each as long as it says. The warm-up is level 0, of
// one shuttle. It isn't over at the n-th:
// another follows it, and another, until it's stopped (at IVMAX at the
// latest: N is how many that is, 99 at most). As a table, valid only as it
// prints, and the last one parsed is kept.
var IV = "i4x240x180x600", IVMAX = 10800, iv1;
function parseI(p) {
  if (iv1 && iv1.k === p) return iv1;
  if (typeof p != "string" || p[0] != "i" || p.length > 17) return;
  var a = p.slice(1).split("x").map(function (x) { return +x; }), n = a[0], w = a[1], r = a[2], W = a.length == 4 ? a[3] : 0, i;
  for (i = 0; i < a.length; i++) if (!(a[i] == Math.floor(a[i]))) return;
  if (a.length < 3 || a.length > 4 || a.length == 4 && !(W >= 60 && W <= 1800) || !(n >= 1 && n <= 20 && w >= 30 && w <= 1200 && r >= 30 && r <= 600 && n * (w + r) + W <= IVMAX) || "i" + a.join("x") != p) return;
  iv1 = { k: p, n: n, w: w, r: r, W: W, N: Math.min(99, Math.floor((IVMAX - W) / (w + r))) };
  return iv1;
}
// The intervals run to their hard part's end, by a result's l and s
function ivDone(l, s) { return l > 0 ? l - 1 + (s > 0 ? 1 : 0) : 0; }
// The speeds a progression runs on: an alternating one's own, else itself
function base(p) { var a = parseA(p); return a ? a.p : p; }
// How a progression alternates, "2x50", or undefined
function alt(p) { var a = parseA(p); return a && a.b + "x" + a.c; }
// Progression p's speeds alternating as a ("2x50"; ALT for none valid), or
// with a undefined not alternating
function withAlt(p, a) {
  p = base(p);
  if (a === undefined || parseI(p)) return p;
  return prog("a" + a + ":" + progText(p)) || "a" + ALT + ":" + progText(p);
}
// With n shuttles per level and alternation a (parseA's), the shuttles of
// the step back after level l: 0 for none
function backs(n, a, l) {
  return a && l > 1 && l < n.length ? Math.max(1, Math.floor((n[Math.max(1, l - a.b) - 1] * a.c + 50) / 100)) : 0;
}
// A course (whole metres, 5 to 100), else undefined
function course(m) {
  return typeof m == "number" && m == Math.floor(m) && m >= 5 && m <= 100 ? m : undefined;
}
// A speed progression: a preset (an index into PROGS: a pair, or POLICE), a
// custom [start, inc] (each rounded to 2 decimals; start 3 to 25, inc 0 to
// 5), a custom table, alternating levels or intervals (its string), else
// undefined
function prog(p) {
  if (typeof p == "string") return parseT(p) || parseA(p) || parseI(p) ? p : undefined;
  if (typeof p == "number") return (PROGS[p] || polT(p)) && p == Math.floor(p) ? p : undefined;
  if (!Array.isArray(p) || p.length != 2 || typeof p[0] != "number" || typeof p[1] != "number") return;
  var s = Math.round(p[0] * 100) / 100, i = Math.round(p[1] * 100) / 100 || 0; // (not -0)
  if (s >= 3 && s <= 25 && i >= 0 && i <= 5) return [s, i];
}
// The course a test with progression p runs on: 15m for the police test
function courseFor(m, p) { return polT(prog(p)) ? 15 : course(m) || 20; }
// A progression as text, as the log's start line and the phone have it:
// "0", "8.5+0.25", a table as itself
function progText(p) { return p && typeof p == "object" ? p[0] + "+" + p[1] : String(p || 0); }
function speed(l, p) { // km/h at level l of progression p
  p = base(p);
  if (polT(p)) return 15 * 3.6 / polT(p).s[l - 1];
  if (parseI(p)) return 0;
  if (typeof p == "string") return parseT(p).v[l - 1];
  if (p && typeof p == "object") return p[0] + p[1] * (l - 1);
  var s = PROGS[p] || PROGS[0];
  return l == 1 ? s[0] : s[1] + 0.5 * (l - 2);
}
// seconds (the police test's are its table's; intervals have none)
function shuttleTime(m, l, p) { return polT(p) ? polT(p).s[l - 1] : m * 3.6 / speed(l, p); }
// Treadmill mode: the incline (%) at level l on an m metre course with
// progression p that takes the work the turns do. Each turn the runner
// speeds up again from a stop: the kinetic energy 1/2 M v^2, once a
// shuttle. Climbing a shuttle's length up a slope takes M g L sin(a), so
// the slope that takes as much has sin(a) = v^2 / (2 g L) (the runner's
// mass M drops out); a treadmill's incline is the grade, 100 tan(a).
// Shown to one decimal. f, the treadmill setting (tmSet): TM_BRAKE counts
// the stop as well (the muscles take the energy then too), so twice the
// work; TM_AIR adds the air a treadmill runner doesn't push through, the
// slope whose pull M g sin(a) is the drag 1/2 rho CdA v^2, for the body
// weight in f (tmKg). A fixed incline in f (tmFixed) is that at every level.
var G = 9.80665, RHO = 1.225, CDA = 0.4; // m/s^2, kg/m^3, m^2
var TM_ON = 1, TM_BRAKE = 2, TM_AIR = 4, TM = 6; // TM: the options until chosen
var TM_FIXED = 8, MAX_FIXED = 150, TM_KG = 2048, KG = 70, MIN_KG = 30, MAX_KG = 200;
var TM_QUIET = 524288; // (2^19) no buzz each shuttle, only each level's
var TM_BRAKES = 1048576, MAX_BRAKES = 19; // (2^20) x 5% steps of braking counted, 0 for all
function incline(m, l, p, f) {
  p = prog(p) || 0;
  var v = speed(l, p) / 3.6, fx = tmFixed(f);
  if (fx !== undefined) return fx / 10;
  var x = Math.min(1, v * v / (2 * G * courseFor(m, p)) * (1 + tmBrake(f) / 100));
  return x < 1 ? 100 * x / Math.sqrt(1 - x * x) + (f & TM_AIR ? air(v, tmKg(f)) : 0) : Infinity;
}
// Air resistance as a slope, %, at v m/s for kg
function air(v, kg) { return 100 * RHO * CDA * v * v / (2 * kg * G); }
// The treadmill setting's fixed incline, tenths of a percent (undefined:
// each level's own) and body weight, kg
function tmFixed(f) { var n = Math.floor(f % TM_KG / TM_FIXED); return n ? n - 1 : undefined; }
function tmBrake(f) { return f & TM_BRAKE ? Math.floor(f / TM_BRAKES) * 5 || 100 : 0; }
function tmKg(f) { return Math.floor(f % TM_QUIET / TM_KG) || KG; }
// The treadmill setting: TM_ON (on), TM_BRAKE and TM_AIR added up, plus
// TM_FIXED x (1 + a fixed incline in tenths of a percent, to MAX_FIXED;
// 0 for each level's own), plus TM_KG x the body weight (MIN_KG to MAX_KG;
// 0 for KG), plus TM_QUIET for no buzz each shuttle, plus TM_BRAKES x the
// 5% steps of the braking TM_BRAKE counts (1 to MAX_BRAKES; 0 for all of
// it; kept with TM_BRAKE off) (both 0.0.20); true is on with TM's options, anything else TM (off)
function tmSet(v) {
  if (v === true) return TM | TM_ON;
  if (typeof v != "number" || v < 0 || v != Math.floor(v)) return TM;
  var kg = Math.floor(v % TM_QUIET / TM_KG), b = Math.floor(v / TM_BRAKES);
  return b <= MAX_BRAKES && Math.floor(v % TM_KG / TM_FIXED) <= MAX_FIXED + 1 && (!kg || kg >= MIN_KG && kg <= MAX_KG) ? v : TM;
}
// A course and progression's table: n, shuttles per level (TESTS for the
// standard speeds on 20 or 15m, POLICE_T's for the police test, a custom
// table's own; else the fewest that make a level last over a minute, the
// rule the standard 20m table follows); q, the levels in the order they're
// run (1, 2, 3... but for alternating ones, whose steps back are in it too,
// negative: 1, 2, -1, 3, -1, 4, -2...), and when each of those starts
// (at[i], and at[q.length] the end) and how many shuttles come before it
// (c). Only the last one is kept: custom ones can be anything.
var made = {};
function table(m, p) {
  p = prog(p) || 0;
  m = courseFor(m, p);
  var k = m + "/" + p;
  if (made.k == k) return made;
  var a = parseA(p), b = base(p), q = [], at = [0], c = [0], t = 0, i, l, s, d;
  var n = polT(b) ? polT(b).n : typeof b == "string" ? parseT(b).n : !b && TESTS[m];
  if (!n) {
    n = [];
    for (l = 1; l <= LEVELS; l++) n.push(Math.floor(60 / shuttleTime(m, l, p)) + 1);
  }
  // the same additions position() makes, so its times are the same
  for (l = 1; l <= n.length; l++) {
    q.push(l);
    if (backs(n, a, l)) q.push(-Math.max(1, l - a.b));
  }
  for (i = 0; i < q.length; i++) {
    d = shuttleTime(m, Math.abs(q[i]), b);
    l = q[i] > 0 ? n[q[i] - 1] : backs(n, a, q[i - 1]);
    for (s = 0; s < l; s++) t += d;
    at.push(t);
    c.push(c[i] + l);
  }
  made = { k: k, n: n, q: q, at: at, c: c };
  return made;
}
function shuttles(m, p) { return parseI(p) ? twos(parseI(p).N) : table(m, p).n; }
function twos(n) { for (var a = []; a.length < n;) a.push(2); return a; }
// A test's course and shuttles per level ({m, n}), as courseFor() and
// shuttles() give them, without making its table or keeping it in made,
// tab1 or alt1: for an old result's test while another runs (sync.js's
// edits), whose table then stays kept for its cues.
function counts(m, p) {
  var a = parseA(p, 1), t, n, l;
  if (a) p = a.p;
  if (parseI(p)) return { m: course(m) || 20, n: shuttles(m, p) };
  t = typeof p == "string" && parseT(p, 1);
  if (t) return { m: course(m) || 20, n: t.n };
  p = prog(p) || 0;
  m = courseFor(m, p);
  if (made.k == m + "/" + p) return { m: m, n: made.n };
  n = polT(p) ? polT(p).n : !p && TESTS[m];
  if (!n) {
    n = [];
    for (l = 1; l <= LEVELS; l++) n.push(Math.floor(60 / shuttleTime(m, l, p)) + 1);
  }
  return { m: m, n: n };
}
// The metres run once a test scores l.s (s from 1): every shuttle of the
// levels before (and of the steps back between them), and s. As counts():
// nothing kept. (Intervals have no distance.)
function ran(m, p, l, s) {
  if (parseI(p)) return 0;
  var a = parseA(p, 1), c = counts(m, p), i;
  for (i = 1; i < l; i++) s += c.n[i - 1] + backs(c.n, a, i);
  return s * c.m;
}
// Where the test is t seconds after the start.
// level/shuttle: current level and shuttles completed in it; total: shuttles completed;
// shuttleStart/nextAt: start and end (s) of the shuttle being run now;
// of: the shuttles it runs at this level now; next: the level it goes to
// after this one (none on the last); up: in a step back (alternating
// levels), the level run before it, the highest reached.
// With intervals, level is the interval, shuttle 0 its hard part and 1 its
// recovery.
function position(m, t, pr) {
  var iv = parseI(pr);
  if (iv) return ivPosition(iv, t);
  var T = table(m, pr), q = T.q, L = q.length, i = 0, l = T.n.length, r;
  pr = prog(pr) || 0;
  m = courseFor(m, pr);
  // the level this is in: the first that ends after t
  while (i < L - 1 && !(T.at[i + 1] > t)) i++;
  if (T.at[i + 1] > t) {
    l = Math.abs(q[i]);
    var d = shuttleTime(m, l, pr), at = T.at[i], total = T.c[i], n = T.c[i + 1] - total;
    for (var s = 0; s < n; s++) {
      if (at + d > t) {
        r = { level: l, shuttle: s, total: total, shuttleStart: at, nextAt: at + d, done: false, of: n };
        if (i < L - 1) r.next = Math.abs(q[i + 1]);
        if (q[i] < 0) r.up = q[i - 1];
        return r;
      }
      at += d;
      total++;
    }
    l = T.n.length;
  }
  return { level: l, shuttle: T.n[l - 1], total: T.c[L], shuttleStart: T.at[L], nextAt: T.at[L], done: true, of: T.n[l - 1] };
}

function ivPosition(iv, t) {
  var W = iv.W;
  if (W && t < W) return { level: 0, shuttle: 0, total: 0, shuttleStart: 0, nextAt: W, done: false, of: 1, next: 1 };
  var c = iv.w + iv.r, i = Math.max(0, Math.floor((t - W) / c)), at = W + i * c, N = iv.N, n = W ? 1 : 0, s, r;
  if (i >= N) return { level: N, shuttle: 2, total: n + 2 * N, shuttleStart: W + N * c, nextAt: W + N * c, done: true, of: 2 };
  s = at + iv.w > t ? 0 : 1;
  r = { level: i + 1, shuttle: s, total: n + 2 * i + s, shuttleStart: s ? at + iv.w : at, nextAt: s ? at + c : at + iv.w, done: false, of: 2 };
  if (i < N - 1) r.next = i + 2;
  return r;
}

// The result is the last fully completed shuttle, a level run to its end
// counting as the next level reached (7.0, not 6.9; the last level's end
// stays its last shuttle, there being no level after it). A step back
// scores nothing: stopped in one, it's the level run before it to its end.
function result(m, p, pr) {
  var tab = shuttles(m, pr);
  if (p.up) return { l: p.up + 1, s: 0 };
  if (p.done) return { l: tab.length, s: tab[tab.length - 1] };
  if (p.shuttle > 0 || p.level > 1) return { l: p.level, s: p.shuttle };
  return { l: 0, s: 0 };
}

/*TABLES_END*/

var st;          // persisted state while a test runs
var log;         // StorageFile
var hr = { bpm: 0, conf: 0 };
// the samples' heart rates this run of the app, the last 30: {t, bpm, conf}
var ticks = [];
// the heart rate while the test is paused, kept aside (not in the log) until
// it's known whether those seconds count: {t, bpm, conf, g}, one each
// `every` ticks (asideN: the ticks so far)
var aside = [], every = 1, asideN = 0;
var ASIDE = 120; // at most this many: then every other one goes
var gps = { speed: NaN, lat: NaN, lon: NaN }; // speed km/h, NaN = no fix
var tBeep, tLog;
var quiet = 0;   // getTime() until which the motor buzzes (turns(): no compass then)
var cueAt;       // when (s since the start) the next cue is due
// If nothing ran the test for longer than this (the watch was off, or it
// crashed), it ended when the log did, not when it was found again.
var GAP = 20; // seconds
// A test paused this long is forgotten, and saved as of the pause.
var PAUSE_MAX = 3600; // seconds
// The seconds in the last test's name: a new one never has the same name
// (a test cancelled and started again within a second), as the phone tells
// tests apart by it.
var lastS = 0;
function named(f) { lastS = Math.max(lastS, parseInt(f.slice(9)) || 0); }

// Vibration cues: one buzz per shuttle, three at each new level (and the start),
// a short one each second of the countdown before it.
// The motor is already at full power, so a longer buzz is the way to a stronger one.
// The first buzz starts at once, before anything else the caller does.
// Two short ones say a beep was missed (turn detection).
var SHUTTLE_BUZZ = 300, LEVEL_BUZZ = 250, GAP_BUZZ = 150, COUNT_BUZZ = 100, MISS_BUZZ = 100; // ms
function cueShuttle() { cue(1, SHUTTLE_BUZZ); }
function cueLevel() { cue(3, LEVEL_BUZZ); }
function cue(n, len) {
  hush(n * len + (n - 1) * GAP_BUZZ);
  var p = Bangle.buzz(len, 1);
  for (var i = 1; i < n; i++) {
    p = p.then(function () { return new Promise(function (r) { setTimeout(r, GAP_BUZZ); }); })
      .then(function () { return Bangle.buzz(len, 1); });
  }
  return p;
}

// The vibration motor is a spinning magnet: the compass readings while it
// buzzes (and a little after), and those before, are left out of the turn
// detection
function hush(ms) { quiet = Math.max(quiet, getTime() + ms / 1000 + 0.1); }

function onHRM(h) { hr.bpm = h.bpm; hr.conf = h.confidence; }
function onGPS(f) {
  if (f.fix && !isNaN(f.speed)) { gps.speed = f.speed; gps.lat = f.lat; gps.lon = f.lon; }
  else gps.speed = gps.lat = gps.lon = NaN;
}
function fmtNum(v, dp) { return isNaN(v) ? "" : v.toFixed(dp); }

// Seconds since the start: negative during the countdown
function now() { return getTime() - st.start; }

function distanceAt(p, t) {
  if (parseI(st.p)) return 0;
  var f = (t - p.shuttleStart) / (p.nextAt - p.shuttleStart);
  if (!(f > 0)) f = 0;
  if (f > 1) f = 1;
  return (p.total + f) * st.m;
}

// Write to the log. A full storage must not stop the cues or leave the test
// stuck, so a failed write is skipped.
function write(s) {
  try { log.write(s); } catch (e) { }
}

// h: the heart rate to write, {bpm, conf} (default the latest reading), and
// g, where it was then (default the latest fix)
function writeSample(t, p, h) {
  if (!h) h = hr;
  var g = h.g || gps;
  write(t.toFixed(1) + "," + Math.round(h.bpm) + "," + Math.round(h.conf) + "," +
    p.level + "," + p.shuttle + "," + distanceAt(p, t).toFixed(1) +
    (st.gps ? "," + fmtNum(g.speed, 1) + "," + fmtNum(g.lat, 6) + "," + fmtNum(g.lon, 6) : "") + "\n");
}

function logTick() {
  if (paused()) return asideTick();
  var t = Math.max(0, now()); // (the start's own can come a hair early)
  if (hr.bpm > 0) {
    st.hrSum += hr.bpm; st.hrN++;
    if (hr.bpm > st.hrMax) st.hrMax = hr.bpm;
  }
  writeSample(t, position(st.m, t, st.p));
  ticks.push({ t: t, bpm: hr.bpm, conf: hr.conf });
  if (ticks.length > 30) ticks.shift();
}

// A second of a pause
function asideTick() {
  if (asideN++ % every || !(hr.bpm > 0)) return;
  aside.push({ t: now(), bpm: hr.bpm, conf: hr.conf, g: st.gps ? { speed: gps.speed, lat: gps.lat, lon: gps.lon } : undefined });
  if (aside.length < ASIDE) return;
  aside = aside.filter(function (a, i) { return !(i & 1); });
  every *= 2;
}

// Rejoined: the pause's heart rate is the test's, as if it had never been
// paused. Into the log, and its average and highest.
function keepAside() {
  var p;
  aside.forEach(function (a) {
    // (the position worked out once a shuttle: it's slow)
    if (!p || a.t >= p.nextAt) p = position(st.m, a.t, st.p);
    if (p.done) return;
    writeSample(a.t, p, a);
    st.hrSum += a.bpm * every; st.hrN += every;
    if (a.bpm > st.hrMax) st.hrMax = a.bpm;
    ticks.push(a);
    if (ticks.length > 30) ticks.shift();
  });
  noAside();
}
function noAside() { aside = []; every = 1; asideN = 0; }

// The heart rate as of t, s since the start: the last sample's at or before
// it (a stop at a moment gone by, the menu's or a pause's, mustn't take the
// reading of now, after the runner stopped: a cliff at the end of the
// graph), else the pause's, else the latest
function hrAt(t) {
  for (var i = ticks.length - 1; i >= 0; i--) if (ticks[i].t <= t + 0.05) return ticks[i];
  if (paused() && st.ph) return { bpm: st.ph[0], conf: st.ph[1] };
  return hr;
}

// The phone (Gadgetbridge) and the App Loader set the watch's clock with
// setTime() when they connect, which would make the test jump. Keep the time
// since the start as it was by moving the start too, and note it in the log
// so the export uses the corrected clock. (Timers aren't affected: they fire
// the same time after they were set whatever the clock says.)
var setTime0;
function onSetTime(t) {
  var d = t - getTime();
  setTime0(t);
  if (!st || !d) return;
  st.start += d;
  write("clock," + d.toFixed(3) + "\n");
  save();
}
function save() { try { S.writeJSON(STATE, st); } catch (e) { } }

// ---------- turn detection ----------
// With misses set (st.ms, 1 to 5; 0 is off), the compass tells when the
// runner turns, and ms beeps in a row reached late (or not at all) stop the
// test, as the test's rules have it (two in a row), its score the last
// shuttle reached in time. st.mt: ms late in the whole test stop it, in a
// row or not; st.mw: warnings only, a late beep is cued and the test goes
// on. A turn is the body facing the other way: the
// compass's reading (in the watch's own axes, averaged over a second, so
// over a stride's arm swing) goes from where it is on the shuttles out to
// where it is on those back. Those two are learnt as the test goes, from
// the middle of each shuttle (where the runner must be running that way),
// so it works whichever way the course lies and however the watch is
// worn. Until they are far enough apart for the readings' spread (SURE),
// no beep counts: a false stop is worse than none.
// st.tn, kept with the state across app changes:
//   a, b: the mean reading going out (odd shuttles) and back, na, nb: how
//   many it's from; v: the readings' mean squared spread about them;
//   sd: the side the runner is on (1 out, -1 back, 0 can't tell), fl: when
//   they last turned, pc: when the last beep was checked (s from the
//   start); k: the next beep to check (the shuttles done when it goes);
//   x: beeps missed in a row; n: missed in all; g: the last made in time
//   (shuttles done); lt: when the last averaged reading was, u: beeps up to
//   this one went with no readings, so can't be told
var MISS = 2;            // misses in a row that stop a test, unless set
var BLK = 0.25, WIN = 4; // s in a block of readings, blocks averaged
var LATE = 1.5;          // s after a beep the runner must have turned by (the middle of the average: about 2 s really)
var SURE = 4;            // (half the gap between out and back)^2 / spread needed to tell
var mag;                 // the readings: {t: when this block ends, c: its [x, y, z, n, start], w: the blocks}

// A misses setting: 0 (off) to 5, else MISS
function misses(v) { return typeof v == "number" && v >= 0 && v <= 5 && v == Math.floor(v) ? v : MISS; }

// The countdown before a test (0.0.29), whole seconds: 1 to MAX_CD, else CD
var CD = 3, MAX_CD = 60;
function cdSet(v) { return typeof v == "number" && v >= 1 && v <= MAX_CD && v == Math.floor(v) ? v : CD; }

function onMag(r) {
  var t = getTime(), b = mag, s, i;
  if (!st || !st.tn || paused()) return;
  // (after a buzz, only what came after it: a turn during a level's cue
  // is seen once the cue is over)
  if (t < quiet) { mag = undefined; return; }
  if (!b || t > b.t + 3) b = mag = { t: t + BLK, c: [0, 0, 0, 0, t], w: [] };
  if (t >= b.t) {
    if (b.c[3]) b.w.push(b.c);
    if (b.w.length > WIN) b.w.shift();
    b.c = [0, 0, 0, 0, t];
    b.t = t + BLK;
    if (b.w.length == WIN) {
      s = [0, 0, 0, 0];
      b.w.forEach(function (c) { for (i = 0; i < 4; i++) s[i] += c[i]; });
      // (at the middle of the time they're from)
      turns([s[0] / s[3], s[1] / s[3], s[2] / s[3]], (b.w[0][4] + t) / 2 - st.start);
      if (!st) return; // (stopped)
    }
  }
  b.c[0] += r.x; b.c[1] += r.y; b.c[2] += r.z; b.c[3]++;
}

// Whether the readings going out and back are far enough apart to tell
function sure(T) {
  var d2 = 0, i;
  for (i = 0; i < 3; i++) d2 += (T.a[i] - T.b[i]) * (T.a[i] - T.b[i]);
  return T.na >= 4 && T.nb >= 4 && d2 / 4 > SURE * T.v ? d2 : 0;
}

// The averaged reading v (x, y, z), from t s after the start
function turns(v, t) {
  var T = st.tn, p = position(st.m, t, st.p), out = p.total % 2 == 0, d2 = sure(T), q = 0, c, n, e = 0, i;
  if (t < 0 || p.done) return;
  // no readings for a while: a turn each way in it looks like none at all
  if (t - T.lt > 3) T.u = position(st.m, t + 1, st.p).total;
  T.lt = t;
  if (!d2) T.sd = 0;
  else {
    // 1 out, -1 back; a turn once past 0.4 the other way
    for (i = 0; i < 3; i++) q += (v[i] - (T.a[i] + T.b[i]) / 2) * (T.a[i] - T.b[i]);
    q = q * 2 / d2;
    if (q > 0.4 && T.sd != 1 || q < -0.4 && T.sd != -1) {
      if (T.sd) T.fl = t;
      T.sd = q > 0 ? 1 : -1;
    }
  }
  // the middle of a shuttle, while the runner is keeping up
  if (!T.x && t - p.shuttleStart > 1.5 && p.nextAt - t > 0.5) {
    c = out ? T.a : T.b;
    n = Math.min(40, out ? ++T.na : ++T.nb);
    for (i = 0; i < 3; i++) { c[i] += (v[i] - c[i]) / n; e += (v[i] - c[i]) * (v[i] - c[i]); }
    T.v += (e - T.v) / Math.min(T.na + T.nb, 40);
  }
  // each beep LATE s on: turned since the last, and facing the next shuttle's way?
  p = position(st.m, t - LATE, st.p);
  while (T.k <= p.total) {
    if (!T.sd || T.k <= T.u) { T.x = 0; T.g = T.k; } // can't tell: as made
    else if (T.sd == (T.k % 2 ? -1 : 1) && T.fl > T.pc) { T.x = 0; T.g = T.k; }
    else {
      T.x++; T.n = (T.n || 0) + 1;
      if (!st.mw && (st.mt ? T.n : T.x) >= st.ms) return stop(false, undefined, T.g);
      cue(2, MISS_BUZZ); emit("miss", { x: lateCount(), k: T.k });
    }
    T.pc = t;
    T.k++;
  }
}

// When the beep after the g-th shuttle went (s from the start)
function beepAt(g) {
  var T = table(st.m, st.p), i = 0;
  while (i < T.q.length - 1 && T.c[i + 1] < g) i++;
  return T.at[i] + (g - T.c[i]) * shuttleTime(st.m, Math.abs(T.q[i]), st.p);
}

// The late beeps that count: in the whole test with st.mt, else in a row
function lateCount() { return st.mt ? st.tn.n || 0 : st.tn.x; }

// The detector, as the app and the phone show it: the test's misses
// setting (of), the late beeps that count (x: in a row, or with mt in the
// whole test), whether it can tell turns yet (ok), and how they count (mt:
// in the whole test, mw: warnings only, never stopping); none with it off
function turnInfo() {
  var T = st.tn;
  if (!T) return;
  var r = { of: st.ms, x: lateCount(), ok: !!T.sd };
  if (st.mt) r.mt = true;
  if (st.mw) r.mw = true;
  return r;
}

function emit(type, data) { Bangle.emit("beeptest", { type: type, data: data }); }

// Tell the Beep Test phone app, if it's connected (sync.js)
function tellPhone() {
  if (NRF.getSecurityStatus().connected) require("beeptest.sync").state();
}

function updateWidget() {
  if (global.WIDGETS && WIDGETS.beeptest) WIDGETS.beeptest.update();
}

// The countdown: a short buzz on whole second k (< 0) before the start, then
// the next one, and at 0 the start. One due now (the first, as it's set up)
// is done at once.
function countdown(k) {
  var ms = (st.start + k - getTime()) * 1000;
  function due() {
    tBeep = undefined;
    if (k < 0) {
      hush(COUNT_BUZZ);
      Bangle.buzz(COUNT_BUZZ, 1);
      countdown(k + 1);
    } else go();
  }
  cueAt = k;
  if (ms <= 0) due();
  else tBeep = setTimeout(due, ms);
}

// The start, at 0: the level cue, then the log from the first sample. (One
// due as it's set up is part of its "start".)
var arming;
function go() {
  cueLevel();
  // Past 0: an app change in the countdown is no longer what a restart
  // without one has to go by (resume()).
  if (st.alive < 0) { st.alive = 0; try { S.writeJSON(STATE, st); } catch (e) { } }
  logTick();
  tLog = setInterval(logTick, 1000);
  schedule(1);
  if (!arming) emit("go");
}

// Schedule the next beep (or, before the start, the next second of the
// countdown). Called on start, on resume and after each beep. started: from
// the start itself, whose timer can fire a hair before 0 (a start moved by
// the phone isn't on a whole millisecond): it's not the countdown's again.
function schedule(started) {
  var t = now();
  // paused: nothing is due but giving up on it
  if (paused()) {
    cueAt = Infinity;
    tBeep = setTimeout(function () { tBeep = undefined; stop(false); }, Math.max(0, st.pz + PAUSE_MAX - t) * 1000);
    return;
  }
  // the next whole second; a start being set up is on one, less the time
  // the setting up took
  if (t < 0 && !started) return countdown(Math.ceil(t - (arming ? 0.3 : 0.001)));
  var p = position(st.m, t + 0.05, st.p);
  if (p.done) { stop(true); return; }
  cueAt = p.nextAt;
  tBeep = setTimeout(function () {
    tBeep = undefined;
    var q = position(st.m, p.nextAt + 0.001, st.p);
    if (q.done) { stop(true); return; }
    if (q.shuttle == 0) {
      cueLevel();
      // exact sample on the level boundary so exported laps line up
      writeSample(p.nextAt, q);
      emit("level", q);
    } else {
      // (a treadmill can do without one each shuttle)
      if (!(st.tm & TM_QUIET)) cueShuttle();
      // (a recovery's start is a lap's too)
      if (parseI(st.p)) writeSample(p.nextAt, q);
      emit("shuttle", q);
    }
    schedule();
  }, (st.start + p.nextAt - getTime()) * 1000);
}

// Sensors on, the log open, the cues (and the samples, once it has started) going
function run() {
  Bangle.on("HRM", onHRM);
  Bangle.setHRMPower(1, "beeptest");
  if (st.gps) {
    Bangle.on("GPS", onGPS);
    Bangle.setGPSPower(1, "beeptest");
  }
  if (st.ms) {
    if (!st.tn) st.tn = { a: [0, 0, 0], b: [0, 0, 0], na: 0, nb: 0, v: 0, sd: 0, fl: -1, pc: 0, k: 1, x: 0, g: 0 };
    mag = undefined;
    Bangle.on("mag", onMag);
    Bangle.setCompassPower(1, "beeptest");
  }
  log = S.open(st.file, "a");
  if (!setTime0) { setTime0 = global.setTime; global.setTime = onSetTime; }
  if (now() >= 0) tLog = setInterval(logTick, 1000);
  schedule();
  updateWidget();
}

function halt() {
  if (tBeep) clearTimeout(tBeep);
  if (tLog) clearInterval(tLog);
  tBeep = tLog = undefined;
  if (setTime0) { global.setTime = setTime0; setTime0 = undefined; }
  Bangle.removeListener("HRM", onHRM);
  Bangle.setHRMPower(0, "beeptest");
  if (st && st.gps) {
    Bangle.removeListener("GPS", onGPS);
    Bangle.setGPSPower(0, "beeptest");
  }
  if (st && st.ms) {
    Bangle.removeListener("mag", onMag);
    Bangle.setCompassPower(0, "beeptest");
    mag = undefined;
  }
}

// Start a test on an m metre course (5 to 100). opts.gps: also record GPS
// speed/position. opts.p: the speed progression (an index into PROGS,
// POLICE, which is always on 15m, a custom [start, inc] or a custom
// table, "t8.5x7;9x8", default 0).
// opts.ms: misses in a row that stop it (turn detection, 1 to 5; 0 or
// none: off); opts.mt: misses in the whole test, not in a row; opts.mw:
// warnings only (a late beep is cued, the test never stopped). opts.tm:
// the treadmill setting (tmSet); on (TM_ON), no turns: turn detection is
// off whatever ms says, and the screens show each level's incline with
// its options. Interval training (p "i4x240x180") has neither turns nor
// inclines: both are off.
// opts.start: start time (ms, as Date.now()). In the future, it counts
// down to it (a buzz each second, the sensors already on); in the past, it begins partway through a test, e.g.
// start(20, {start: Date.now() - 400000}) when testing on the watch.
exports.start = function (m, opts) {
  if (st) return;
  opts = opts || {};
  var p = prog(opts.p) || 0;
  m = courseFor(m, p);
  var start = opts.start ? opts.start / 1000 : getTime();
  var s = Math.floor(start);
  if (s <= lastS) s = lastS + 1;
  lastS = s;
  var tm = tmSet(opts.tm) & TM_ON && !parseI(p) ? tmSet(opts.tm) : 0;
  st = { start: start, m: m, file: "beeptest." + s + ".csv", hrSum: 0, hrN: 0, hrMax: 0, gps: !!opts.gps, p: p, ms: opts.ms > 0 && !tm && !parseI(p) ? misses(opts.ms) : 0 };
  if (tm) st.tm = tm;
  if (st.ms && opts.mt) st.mt = 1;
  if (st.ms && opts.mw) st.mw = 1;
  gps.speed = gps.lat = gps.lon = NaN;
  hr.bpm = hr.conf = 0; // (the last test's reading isn't this one's)
  ticks = [];
  noAside();
  S.writeJSON(STATE, st);
  log = S.open(st.file, "w");
  write("start," + Math.round(start * 1000) + "," + new Date().getTimezoneOffset() + "," + m + "," + progText(st.p) + "\n");
  var on = now() >= 0;
  if (on) cueLevel();
  arming = 1;
  run();
  arming = 0;
  if (on) logTick();
  emit("start");
  tellPhone();
};

// Move the start by d seconds (less than 0: sooner): the phone app lining
// the watch's test up with its own clock (sync.js, beeptest-shift), as it
// can't know how long its start took to get here. Only in the countdown,
// and only while that leaves the start ahead: true if it was moved. The
// log notes it as a clock change, which is what it is to the export.
exports.shift = function (d) {
  if (!st || typeof d != "number" || !(d >= -2 && d <= 2) || !(now() < 0) || !(now() - d < -0.05)) return false;
  if (!d) return true;
  st.start += d;
  write("clock," + d.toFixed(3) + "\n");
  try { S.writeJSON(STATE, st); } catch (e) { }
  if (tBeep) clearTimeout(tBeep);
  tBeep = undefined;
  schedule();
  return true;
};

// ---------- pausing ----------
// While a test is paused (from the phone: sync.js, beeptest-pause) there are
// no cues, no samples in its log (the heart rate is kept aside, for a
// Rejoin) and no turn detection, and it is where it was: st.pz, s since the start. Its clock runs on underneath, so it can go
// on either from there (the start moved by as long as the pause was) or
// where it would be by now. st.pn: the last pause's number, as the phone
// counts them (what "live" says it has heard).
function paused() { return st.pz !== undefined; }
// Where the test is, s since the start
function reached() { return paused() ? st.pz : now(); }

// n: the pause's number; at: when it was, s since the start (default now):
// true if it's paused by this
exports.pause = function (n, at) {
  var t = st ? now() : -1;
  if (!(t >= 0) || paused() || n <= st.pn) return false;
  if (n) st.pn = n;
  st.pz = at >= 0 && at < t + 1 ? at : t;
  // the heart rate as of the pause, for a stop while paused after an app change
  var h = hrAt(st.pz);
  st.ph = [h.bpm, h.conf];
  if (tBeep) clearTimeout(tBeep);
  if (tLog) clearInterval(tLog);
  tBeep = undefined;
  noAside();
  tLog = setInterval(logTick, 1000);
  schedule();
  save();
  emit("pause");
  return true;
};

// The pause is over, the start moved d seconds later (0: the test is where
// it would be without it; none: it goes on from where it was paused).
// n: that pause's number, for one the watch never heard of (its d counts
// all the same)
exports.unpause = function (n, d) {
  if (!st || !(paused() ? !(n < st.pn) : n > (st.pn || 0))) return false;
  if (d === undefined) d = now() - st.pz;
  if (!(d >= 0 && d <= PAUSE_MAX + 60)) return false;
  if (n) st.pn = n;
  if (d) noAside();
  delete st.pz;
  delete st.ph;
  if (d) {
    st.start += d;
    // to the export, a change of the clock
    write("clock," + d.toFixed(3) + "\n");
  }
  var t = now(), T = st.tn;
  if (T) {
    // the runner may have turned any way: the next beep can't be told
    T.u = position(st.m, t, st.p).total + 1;
    T.sd = 0;
    mag = undefined;
  }
  if (tBeep) clearTimeout(tBeep);
  if (tLog) clearInterval(tLog);
  tBeep = undefined;
  tLog = setInterval(logTick, 1000);
  save();
  emit("unpause");
  schedule();
  if (st) keepAside(); // (not if it's over by now)
  return true;
};

// Resume a test after an app change (called from the boot file)
exports.resume = function () {
  if (st) return true;
  st = S.readJSON(STATE, 1);
  if (!st || !st.start) { st = undefined; return false; }
  named(st.file);
  var t = now(), last = t;
  // still counting down
  if (t < 0) { run(); return true; }
  if (st.alive < 0) {
    // the app changed during the countdown, and the start went by meanwhile
    if (t > GAP) { cancel(); return false; }
    run();
    if (t < 1) cueLevel(); // the start's cue, a little late
    writeSample(0, position(st.m, 0, st.p));
    st.alive = 0;
    try { S.writeJSON(STATE, st); } catch (e) { }
    return true;
  }
  if (paused()) {
    if (t - st.pz < PAUSE_MAX) { run(); return true; }
    log = S.open(st.file, "a");
    stop(false);
    return false;
  }
  // An app change saves the time it happened (on "kill"). Without a recent
  // one, the watch was off or crashed: see when the log stopped.
  if (!(t - st.alive < GAP)) last = lastLogTime(st.file);
  if (t - last > GAP || position(st.m, t, st.p).done) {
    // nothing ran it for a while, or it would have ended: close it off
    log = S.open(st.file, "a");
    if (t - last > GAP) stop(false, last);
    else stop(true);
    return false;
  }
  run();
  return true;
};

// Time (s since the start) of the last sample in a test's log. With none
// (nothing could be written), now: carry on as before.
function lastLogTime(file) {
  var f = S.open(file, "r"), tail = "", s;
  while ((s = f.read(1024)) !== undefined) tail = (tail + s).slice(-200);
  var lines = tail.split("\n");
  for (var i = lines.length - 1; i >= 0; i--) {
    var v = parseFloat(lines[i]);
    if (v >= 0) return v;
  }
  return now();
}

// Abandon the test: no result, and its HR log is deleted
function cancel() {
  if (!st) return;
  var f = st.file;
  halt();
  log = undefined;
  S.open(f, "r").erase();
  S.erase(STATE);
  st = undefined;
  updateWidget();
  emit("cancel", { f: f });
  tellPhone();
}

// Stop the test. at: seconds since start when the runner dropped out (default now).
// upTo: the shuttles reached in time, when turn detection stopped it (the
// score is theirs; the time and the log go on to now).
// Before the start (in the countdown) there's nothing to save: it's a cancel.
// (Espruino doesn't hoist functions in modules, so exports go after the definition.)
function stop(completed, at, upTo) {
  if (!st) return;
  var t = at !== undefined ? at : reached();
  if (!completed && !(t >= 0)) return cancel();
  halt();
  var p = position(st.m, t, st.p);
  if (completed) { p = position(st.m, 1e9, st.p); t = p.nextAt; }
  writeSample(t, p, hrAt(t));
  var q = upTo !== undefined ? position(st.m, beepAt(upTo) + 0.001, st.p) : p, r = result(st.m, q, st.p);
  var res = {
    t: Math.round(st.start * 1000), m: st.m, p: st.p || 0, l: r.l, s: r.s,
    d: parseI(st.p) ? 0 : q.total * st.m, dur: Math.round(t),
    max: st.hrMax, avg: st.hrN ? Math.round(st.hrSum / st.hrN) : 0, f: st.file
  };
  if (upTo !== undefined) res.late = lateCount(); // (stopped for so many beeps missed)
  if (st.tm) res.tm = st.tm; // (on a treadmill, and its options)
  write("end," + t.toFixed(1) + "," + res.l + "," + res.s + "," + res.d + "," + res.max + "," + res.avg + "\n");
  log = undefined;
  var hist = S.readJSON(HISTORY, 1) || [];
  hist.unshift(res);
  while (hist.length > 30) hist.pop();
  st = undefined;
  try { S.writeJSON(HISTORY, hist); } catch (e) { }
  oldLogs(hist);
  S.erase(STATE);
  cue(2, 350);
  updateWidget();
  emit("done", res);
  tellPhone();
  return res;
}
exports.stop = stop;
exports.cancel = cancel;

// A score, "7.0", as result() gives it: a level's last shuttle read as the
// next level's 0 (6.9 is 7.0). For results from before 0.0.19, which
// scored a level run to its end as its last shuttle, and scores edited on
// the phone, which it sends that way (a watch from before takes no other).
// The last level's last shuttle stays (no level comes after it).
// With alternating levels a level's 0 is reached once the step back before
// it is run, which d, the metres run, says: 5.9 as level 5 ends, 5.9+1 a
// shuttle into the step back, 6.0 at its end (and without d).
// With intervals, how many were run: "4".
function score(m, p, l, s, d) {
  if (parseI(p)) return String(ivDone(l, s));
  var n = counts(m, p).n, b, k;
  if (l >= 1 && l < n.length && s >= n[l - 1]) { l++; s = 0; }
  if (l > 1 && !s && d !== undefined && (b = backs(n, parseA(p, 1), l - 1))) {
    k = (d - ran(m, p, l - 1, n[l - 2])) / courseFor(m, p);
    if (k < b) return l - 1 + "." + n[l - 2] + (k > 0 ? "+" + k : "");
  }
  return l + "." + s;
}
exports.score = score;

// The logs of results gone from the history (past the last 30) stay for
// the App Loader (and a phone that hasn't fetched them), but only the
// newest OLD_LOGS: each test would otherwise leave one, and Storage fills
var OLD_LOGS = 10;
function oldLogs(hist) {
  var keep = {};
  hist.forEach(function (h) { if (h.f) keep[h.f] = 1; });
  var old = S.list(/^beeptest\.\d+\.csv\x01$/).map(function (n) { return n.slice(0, -1); })
    .filter(function (n) { return !keep[n]; })
    .sort(function (a, b) { return a.slice(9, -4) - b.slice(9, -4); });
  while (old.length > OLD_LOGS) S.open(old.shift(), "r").erase();
}

// A test is counting down or running
exports.active = function () { return !!st; };

// Live status for the app and widget (t < 0 during the countdown)
exports.status = function () {
  if (!st) return;
  var t = reached(), p = position(st.m, t, st.p);
  return {
    paused: paused(),
    m: st.m, t: t, level: p.level, shuttle: p.shuttle, shuttles: p.of, next: p.next, up: p.up, alt: alt(st.p), p: st.p || 0,
    iv: parseI(st.p), total: p.total, dist: parseI(st.p) ? 0 : p.total * st.m, speed: speed(p.level, st.p),
    left: p.nextAt - t, dur: p.nextAt - p.shuttleStart, bpm: hr.bpm,
    gps: st.gps, gpsSpeed: gps.speed, f: st.file, turn: turnInfo(), tm: st.tm || 0
  };
};

// The little the phone's live view needs, without working out the position
// (sync.js sends it every second): next is the time to the next cue (s)
exports.info = function () {
  if (!st) return;
  var t = now();
  return { f: st.file, m: st.m, p: st.p, gps: st.gps, t: t, bpm: hr.bpm, gs: gps.speed, next: cueAt - t, turn: turnInfo(), tm: st.tm || 0, pn: st.pn, pz: st.pz };
};

exports.TESTS = TESTS;
exports.position = position;
exports.result = result;
exports.speed = speed;
exports.shuttleTime = shuttleTime;
exports.incline = incline;
exports.tmSet = tmSet;
exports.TM_ON = TM_ON;
exports.TM_BRAKE = TM_BRAKE;
exports.TM_AIR = TM_AIR;
exports.tmFixed = tmFixed;
exports.tmKg = tmKg;
exports.TM_QUIET = TM_QUIET;
exports.tmBrake = tmBrake;
exports.shuttles = shuttles;
exports.counts = counts;
exports.ran = ran;
exports.base = base;
exports.alt = alt;
exports.ALT = ALT;
exports.ALTMAX = ALTMAX;
exports.withAlt = withAlt;
exports.interval = parseI;
exports.IV = IV;
// The tables kept, for the tests: made's key and tab1's string.
exports.kept = function () { return [made.k, tab1 && tab1.k]; };
exports.PROGS = PROGS;
exports.misses = misses;
exports.MISS = MISS;
exports.cdSet = cdSet;
exports.MAX_CD = MAX_CD;
exports.POLICE = POLICE;
exports.POLICE_DOC = POLICE_DOC;
exports.isPolice = function (p) { return !!polT(p); };
exports.courseFor = courseFor;
exports.course = course;
exports.prog = prog;
exports.progText = progText;

// keep the heart rate stats when the running app is replaced
E.on("kill", function () {
  if (!st) return;
  st.alive = now();
  try { S.writeJSON(STATE, st); } catch (e) { }
});
