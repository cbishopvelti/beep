// Beep Test - multistage shuttle run (20m, 15m or any course) for Bangle.js 2
// The test itself runs in the "beeptest" module (lib.js), which the boot file
// resumes on every app load, so it carries on if you go back to the clock.
//
// Controls: short button press opens the menu, long press goes to the clock
// (the test keeps running and the widget shows it), tap the screen to start.

var storage = require("Storage");
var bt = global.beepTest = require("beeptest");
bt.resume(); // in case the boot file didn't run (it usually has already)
var SETTINGS = "beeptest.settings.json";
var HISTORY = "beeptest.json";

/* The settings: m the course, p the speeds (an index into bt.PROGS,
   bt.POLICE, the UK police test, always on 15m, custom [start, inc] or a
   custom table, "t8.5x7;9x8", kept as its string, or any of them
   alternating levels, "a2x50:0", bt.withAlt, or interval training,
   "i4x240x180", bt.interval, which has no course or speeds), iv the
   intervals last set (on the phone) and bp the speeds they took the place
   of, which Intervals turns on and back off to, al how they alternated last
   ("2x50", set on the phone), which Alternating turns on again, gps, miss (the beeps
   missed in a row that stop a test, from turn detection: 0 off, 1 to 5,
   default 2), mt (true: those in the whole test, not in a row), mw (true:
   warnings only, the test isn't stopped), tm (treadmill mode, lib.js
   tmSet: bt.TM_ON on, with no turns, so no turn detection, and each
   level's incline shown, and the incline's options, bt.TM_BRAKE and
   bt.TM_AIR, chosen on the phone), cd (the countdown before a test, 1 to 60
   s, default 3: bt.cdSet); cm and cp the
   last custom course and speeds the phone set, which
   Course and Mode offer after the standard ones. Mode lists the presets
   by their speeds, not their index (a new one has the next index): 8, 9 /
   8, 8.5 / 8.5, 9 / 8.5, 9.5, then the police test */
var settings, courses, speeds;
function readSettings() {
  var s = settings = storage.readJSON(SETTINGS, 1) || {};
  s.m = bt.course(s.m) || 20;
  s.p = bt.prog(s.p) || 0;
  s.m = bt.courseFor(s.m, s.p);
  if (s.tm !== undefined) s.tm = bt.tmSet(s.tm);
  if (s.cd !== undefined) s.cd = bt.cdSet(s.cd);
  if (s.mt !== true) delete s.mt;
  if (s.mw !== true) delete s.mw;
  if (s.m != 20 && s.m != 15) s.cm = s.m;
  var q = bt.base(s.p);
  if (bt.interval(q)) s.iv = q;
  else if (typeof q != "number") s.cp = q;
  if (!bt.interval(s.iv)) delete s.iv;
  s.bp = bt.prog(s.bp);
  if (s.bp === undefined || bt.interval(s.bp)) delete s.bp;
  if (bt.alt(s.p)) s.al = bt.alt(s.p);
  if (!bt.course(s.cm) || s.cm == 20 || s.cm == 15) delete s.cm;
  var c = bt.prog(s.cp);
  if (c === undefined || typeof c == "number" || bt.interval(c)) delete s.cp;
  else s.cp = c;
  courses = [20, 15];
  if (s.cm) courses.push(s.cm);
  speeds = [0, 1, 4, 2, bt.POLICE, bt.POLICE_DOC];
  if (s.cp) speeds.push(s.cp);
}
readSettings();

var view;      // "ready", "countdown", "run", "result", "menu"
var timers = {};

function clearTimers() {
  for (var k in timers) { clearTimeout(timers[k]); clearInterval(timers[k]); }
  timers = {};
}

// A speed in km/h with one decimal, or two if it has them: 8.0, 8.75
function kmh(v) {
  v = Math.round(v * 100);
  return (v / 100).toFixed(v % 10 ? 2 : 1);
}

// A level's speed as the screens show it: the police test's (from its
// table's times) with one decimal, 7.8
function levelKmh(l, p) {
  var v = bt.speed(l, p);
  return bt.isPolice(p) ? v.toFixed(1) : kmh(v);
}

// Treadmill mode: level l's incline with the setting's options f, "1.3%"
function fmtIncline(m, l, p, f) {
  // infinite when no slope can do it (braking, fast, on a short course)
  var v = bt.incline(m, l, p, f);
  return (isFinite(v) ? v.toFixed(1) : "--") + "%";
}
// Treadmill mode is on
function onTm() { return bt.tmSet(settings.tm) & bt.TM_ON; }

// A speed progression as its first speeds, "8.0, 9.0, 9.5... km/h", or
// "UK police test", or "Custom table" (not parsed: a result's or the
// setting's is valid already)
function fmtSpeeds(p) {
  var iv = bt.interval(p);
  if (iv) return iv.n + " x " + fmtTime(iv.w) + " hard, " + fmtTime(iv.r) + " easy";
  // alternating levels: "8.0, 9.0... 2 back 50%"
  var a = bt.alt(p);
  if (a) {
    p = bt.base(p);
    return (typeof p == "string" ? "Custom table, " : bt.isPolice(p) ? fmtProg(p) + ", " :
      levelKmh(1, p) + ", " + levelKmh(2, p) + "... ") + a.replace("x", " back ") + "%";
  }
  if (typeof p == "string") return "Custom table";
  p = bt.prog(p) || 0;
  if (p === bt.POLICE) return "UK police test";
  if (p === bt.POLICE_DOC) return "UK police, printed";
  return [1, 2, 3].map(function (l) { return levelKmh(l, p); }).join(", ") + "... km/h";
}

// A progression in the menu: "8, 9" (the first two levels), custom
// "8.5 +0.25", "Police 15m", or a custom table, "Table"
function fmtProg(p) {
  if (p === bt.POLICE) return "Police 15m";
  if (p === bt.POLICE_DOC) return "Police doc";
  if (typeof p == "string") return "Table";
  return typeof p == "object" ? p[0] + " +" + p[1] : bt.PROGS[p].join(", ");
}

// A result's course, "15m", "police" for the police test, or "table" for
// a custom table (as short: the Results list has little room), and "alt"
// with alternating levels, or "intervals"
function fmtCourse(res) {
  if (bt.interval(res.p)) return "intervals";
  var p = bt.base(res.p);
  return (bt.isPolice(p) ? "police" : typeof p == "string" ? "table" : (res.m || 20) + "m") +
    (p !== res.p ? " alt" : "") + (res.tm ? " tm" : "");
}

/* A result's score, "8.1", the one the phone edited when it has one
   ("7.3*": the star marks it; the recorded l and s stay on the entry, and
   the result screen says them). A level run to its end is the next one's
   0 (bt.score: 7.0, not 6.9, older results too), but with alternating
   levels only once the step back after it is run ("6.10+3" 3 into it) */
function fmtScore(res) {
  return res.el !== undefined ? bt.score(res.m, res.p, res.el, res.es) + "*" : fmtRecorded(res);
}
function fmtRecorded(res) { return bt.score(res.m, res.p, res.l, res.s, res.d); }

function fmtTime(s) {
  s = Math.floor(s);
  var m = Math.floor(s / 60);
  s = s % 60;
  return m + ":" + (s < 10 ? "0" : "") + s;
}

function heart(x, y, r) {
  g.setColor(g.theme.dark ? "#f44" : "#c00");
  g.fillCircle(x - r / 2, y, r / 2).fillCircle(x + r / 2, y, r / 2);
  g.fillPoly([x - r, y + 1, x + r, y + 1, x, y + r * 1.3]);
  g.setColor(g.theme.fg);
}


// A custom screen: short button press opens the menu. A long press is left to
// the firmware, which goes back to the clock, and so does a swipe right. A test
// keeps running at the clock either way (the widget taps back into it).
function setScreen(name, opts) {
  opts = opts || {};
  E.showMenu();
  clearTimers();
  view = name;
  var down;
  var w = setWatch(function (e) {
    if (e.state) { down = e.time; return; }
    // released: only a short press counts (a long hold goes to the clock)
    if (down !== undefined && e.time - down < 1) (opts.btn || showMenu)();
    down = undefined;
  }, BTN1, { edge: "both", repeat: true, debounce: 25 });
  Bangle.setUI({
    mode: "custom",
    touch: opts.touch,
    // (in the countdown, that's no test: as when the countdown was the app's own)
    swipe: function (lr) {
      if (lr <= 0) return;
      if (view == "countdown") bt.cancel();
      load();
    },
    remove: function () { clearWatch(w); clearTimers(); if (opts.remove) opts.remove(); }
  });
  g.reset().clearRect(Bangle.appRect);
}

// ---------- ready ----------
function showReady() {
  if (bt.active()) return showRun();
  setScreen("ready", { touch: startCountdown });
  var R = Bangle.appRect, cx = R.x + R.w / 2;
  g.setFontAlign(0, -1).setFont("6x8", 2).drawString(bt.interval(settings.p) ? "Intervals" : onTm() ? "Treadmill" : "Beep Test", cx, R.y + 4);
  var iv = bt.interval(settings.p);
  g.setFont("Vector", iv ? 32 : 40).drawString(iv ? iv.n + " x " + fmtTime(iv.w) : settings.m + "m", cx, R.y + (iv ? 28 : 24));
  g.setFont("6x8").drawString(iv ? (iv.W ? "" : "hard, ") + fmtTime(iv.r) + " recovery" + (iv.W ? ", " + fmtTime(iv.W) + " warm-up" : "") : fmtSpeeds(settings.p), cx, R.y + 64);
  g.setFont("6x8", 2).drawString("Tap to start", cx, R.y + 80);
  var last = (storage.readJSON(HISTORY, 1) || [])[0];
  g.setFont("6x8");
  if (last) g.drawString("Last: " + fmtScore(last) + " (" + fmtCourse(last) + ")", cx, R.y + 104);
}

// ---------- countdown ----------
// The engine counts down to a start settings.cd s from now (a buzz a second,
// the heart rate monitor already on, so there's a reading at the start),
// and its "start" event brings up the countdown screen (below), as for a
// test the phone starts. It carries on at the clock, like the test.
function startCountdown() {
  bt.start(settings.m, { gps: settings.gps, p: settings.p, ms: bt.misses(settings.miss), mt: settings.mt, mw: settings.mw, tm: bt.tmSet(settings.tm), start: (getTime() + bt.cdSet(settings.cd)) * 1000 });
}

// The countdown screen, from the engine's status (t < 0). It redraws on
// each whole second, so the number changes with the buzz. On a treadmill
// it says what to set it to: level 1's speed and incline.
function drawCountdown(s) {
  var R = Bangle.appRect, cx = R.x + R.w / 2;
  g.reset().clearRect(R);
  g.setFontAlign(0, 0).setFont("6x8", 2).drawString("Get ready" + (s.iv ? "" : " " + s.m + "m"), cx, R.y + 20);
  g.setFont("Vector", 60).drawString(Math.ceil(-s.t), cx, R.y + R.h / 2 + 5);
  var set = s.tm && levelKmh(1, s.p) + "km/h " + fmtIncline(s.m, 1, s.p, s.tm);
  if (set) {
    g.setFont("6x8", 2);
    if (g.stringWidth(set) > R.w - 4) g.setFont("6x8");
    g.drawString(set, cx, R.y2 - 12);
  } else g.setFont("6x8").drawString(fmtSpeeds(s.p), cx, R.y2 - 10);
  if (timers.cd) clearTimeout(timers.cd);
  timers.cd = setTimeout(drawRun, (-s.t % 1) * 1000 + 5);
}

// ---------- running ----------
// The watch locks and dims as usual during a test. While it's locked the
// screen redraws once a second instead of four times, to save battery.
// The button opens the menu, or in the countdown cancels it.
function showRun() {
  function rate() {
    if (timers.draw) clearInterval(timers.draw);
    timers.draw = setInterval(drawRun, Bangle.isLocked() ? 1000 : 250);
    drawRun();
  }
  setScreen("run", {
    btn: function () {
      if (view != "countdown") return showMenu();
      bt.cancel(); // (the "cancel" event brings the start screen back)
      if (view != "ready") showReady();
    },
    remove: function () { Bangle.removeListener("lock", rate); }
  });
  Bangle.on("lock", rate);
  rate();
}

// A progress bar inside a box, filled from a to b (0..1) in colour c
function bar(x1, y1, x2, y2, a, b, c) {
  if (b > a) g.setColor(c).fillRect(x1 + (x2 - x1) * a, y1, x1 + (x2 - x1) * b, y2);
  g.setColor(g.theme.fg);
}

function drawRun() {
  var s = bt.status();
  if (!s) return;
  view = s.t < 0 ? "countdown" : "run";
  if (s.t < 0) return drawCountdown(s);
  if (s.iv) return drawInterval(s);
  var R = Bangle.appRect, cx = R.x + R.w / 2;
  var f = 1 - s.left / s.dur; // through this shuttle
  if (f < 0) f = 0;
  if (f > 1) f = 1;
  var lf = (s.shuttle + f) / s.shuttles; // through this level (its shuttles all take as long)
  var dark = g.theme.dark, cS = "#0f0", cL = dark ? "#0ff" : "#00f";
  g.reset().clearRect(R);
  // (in a step back, alternating levels, the level it's back to)
  g.setFontAlign(0, -1).setFont("6x8").setColor(cL).drawString(s.up ? "BACK TO" : "LEVEL", R.x + R.w / 4, R.y + 2);
  g.setColor(dark ? cS : "#080").drawString("SHUTTLE", R.x + 3 * R.w / 4, R.y + 2).setColor(g.theme.fg);
  g.setFont("Vector", 44).drawString(s.level, R.x + R.w / 4, R.y + 12);
  g.setFont("Vector", s.shuttles > 9 ? 26 : 30).drawString((s.shuttle + 1) + "/" + s.shuttles, R.x + 3 * R.w / 4, R.y + 18);
  // one box, two bars the same size: this shuttle (it fills over one shuttle and
  // empties over the next, full or empty at each buzz), then this level
  var by = R.y + 58, odd = s.total % 2;
  g.drawRect(R.x + 4, by, R.x2 - 4, by + 19);
  bar(R.x + 6, by + 2, R.x2 - 6, by + 8, odd ? f : 0, odd ? 1 : f, cS);
  bar(R.x + 6, by + 11, R.x2 - 6, by + 17, 0, lf, cL);
  // a beep missed (turn detection): red, how many of the misses that stop it.
  // On a treadmill, a running level says what the next level's speed and
  // incline will be, and the seconds to its buzz.
  // With alternating levels the next level is said too.
  var tn = s.turn, late = tn && tn.x > 0, lvEnd = s.left + (s.shuttles - s.shuttle - 1) * s.dur,
    next = s.tm && s.next;
  g.setFont("6x8").setFontAlign(0, -1);
  if (late) g.setColor(dark ? "#f44" : "#c00");
  if (next) g.setColor(cL);
  g.drawString(next ? "NEXT " + levelKmh(next, s.p) + "km/h " + fmtIncline(s.m, next, s.p, s.tm) + " " + Math.max(0, lvEnd).toFixed(0) + "s" :
    (late ? "LATE " + tn.x + (tn.mw ? "" : "/" + tn.of) : s.m + "m") + "  " + Math.max(0, s.left).toFixed(1) + "s" + (s.alt && s.next ? "  NEXT " + s.next : ""), cx, by + 22);
  if (s.paused) {
    g.clearRect(R.x, by + 21, R.x2, by + 31).setColor(dark ? "#fc0" : "#a50").drawString("PAUSED  " + s.m + "m", cx, by + 22);
  }
  g.setColor(g.theme.fg);
  // heart rate and target speed side by side, the same size
  var ry = by + 32;
  heart(R.x + 14, ry + 10, 8);
  g.setFont("Vector", 26).setFontAlign(-1, -1).drawString(s.bpm > 0 ? Math.round(s.bpm) : "--", R.x + 28, ry);
  var v = levelKmh(s.level, s.p);
  if (v.length > 4) g.setFont("Vector", 20);
  g.setFontAlign(1, -1).drawString(v, R.x2 - 30, ry + (v.length > 4 ? 4 : 0));
  g.setFont("6x8").setFontAlign(1, 1).drawString("km/h", R.x2 - 4, ry + 22);
  // the distance, or on a treadmill the incline (and the distance by the time)
  g.setFont("Vector", 20).setFontAlign(0, -1).drawString(s.tm ? fmtIncline(s.m, s.level, s.p, s.tm) + " incline" : s.dist + "m", cx, ry + 28);
  g.setFont("6x8").setFontAlign(-1, 1).drawString(fmtTime(s.t) + (s.tm ? "  " + s.dist + "m" : ""), R.x + 4, R.y2 - 2);
  if (s.gps) g.setFontAlign(1, 1).drawString("GPS " + (isNaN(s.gpsSpeed) ? "--" : s.gpsSpeed.toFixed(1)) + " km/h", R.x2 - 4, R.y2 - 2);
}

// Interval training: the interval (of those planned; past them, the extra
// ones have only their number), hard or recovery with the time left in it,
// and the heart rate. The bars: this part, and the whole interval. Before the
// first, the warm-up (level 0). The last one planned has no recovery: from it
// on, a recovery is an extra one's, before its hard part.
function drawInterval(s) {
  var R = Bangle.appRect, cx = R.x + R.w / 2, iv = s.iv, warm = !s.level, rest = warm || s.shuttle > 0, by = R.y + 92;
  var n = s.level + (rest && !warm && s.level >= iv.n ? 1 : 0), x = n > iv.n;
  var dark = g.theme.dark, cH = dark ? "#f44" : "#c00", cR = dark ? "#0f0" : "#080", c = rest ? cR : cH;
  var f = Math.max(0, Math.min(1, 1 - s.left / s.dur)), all = warm ? iv.W : n == iv.n ? iv.w : iv.w + iv.r;
  g.reset().clearRect(R).setFontAlign(0, -1).setFont("6x8", 2);
  g.drawString(warm ? iv.n + " x " + fmtTime(iv.w) : (x ? "Extra " + n : n + " of " + iv.n), cx, R.y + 4);
  g.setColor(c).drawString(s.paused ? "PAUSED" : warm ? "WARM UP" : rest ? "RECOVER" : "HARD", cx, R.y + 24);
  g.setColor(g.theme.fg).setFont("Vector", 44).drawString(fmtTime(Math.ceil(s.left)), cx, R.y + 44);
  g.drawRect(R.x + 4, by, R.x2 - 4, by + 19);
  bar(R.x + 6, by + 2, R.x2 - 6, by + 8, 0, f, c);
  bar(R.x + 6, by + 11, R.x2 - 6, by + 17, 0, ((warm || rest == x ? 0 : x ? iv.r : rest ? iv.w : 0) + f * s.dur) / all, dark ? "#0ff" : "#00f");
  heart(R.x + 14, by + 37, 8);
  g.setFont("Vector", 26).setFontAlign(-1, -1).drawString(s.bpm > 0 ? Math.round(s.bpm) : "--", R.x + 28, by + 27);
  g.setFont("6x8").setFontAlign(1, 1).drawString(fmtTime(s.t), R.x2 - 4, by + 49);
}

// The test started (here or from the phone), ended, or was cancelled
// (from the phone, say) while its screens show
Bangle.on("beeptest", function (e) {
  var on = view == "run" || view == "countdown" || view == "menu";
  if (e.type == "start") showRun();
  else if (e.type == "done" && on) showResult(e.data, showReady);
  else if (e.type == "cancel" && on) showReady();
  else if ((e.type == "pause" || e.type == "unpause") && view == "menu" && menuOf == "main") showMenu();
});

// ---------- menu ----------
// stopAt: when the menu was first opened, if it is being shown again;
// sel: the item to show chosen (the menu rebuilt where it was)
var menuOf; // which menu shows: "main", "history" or "entry" (to redraw it)
function showMenu(stopAt, sel) {
  view = "menu";
  menuOf = "main";
  var m;
  if (bt.active()) {
    // the moment the button was pressed counts as dropping out
    if (typeof stopAt != "number") stopAt = bt.status().t;
    m = {
      "": { title: bt.status().paused ? "Test paused" : "Test running", back: showRun },
      "Back to test": showRun,
      "Stop & save": function () {
        var res = bt.stop(false, stopAt);
        if (res) showResult(res, showReady);
        else showReady();
      },
      "Cancel test": function () {
        E.showPrompt("Cancel without saving?").then(function (ok) {
          if (ok) { bt.cancel(); showReady(); }
          else showMenu(stopAt);
        });
      }
    };
    // paused, from the phone: on from there, or where it'd be by now
    if (bt.status().paused) {
      m["Resume"] = function () { bt.unpause(); showRun(); };
      m["Rejoin"] = function () { bt.unpause(undefined, 0); showRun(); };
    }
  } else {
    // a change that shows or hides items (Treadmill, Auto stop) builds it
    // again, with the item changed still chosen
    var iv = bt.interval(settings.p);
    var again = function (i) { setTimeout(function () { if (view == "menu" && menuOf == "main") showMenu(undefined, i); }, 10); };
    m = {
      "": { title: "Beep Test", back: showReady, selected: sel },
      "Start test": startCountdown,
      // the speeds, or last intervals: hard parts and recoveries by the
      // clock, with no course or speeds (set on the phone)
      "Mode": {
        value: iv ? speeds.length : typeof bt.base(settings.p) != "number" ? speeds.length - 1 : speeds.indexOf(bt.base(settings.p)),
        min: 0, max: speeds.length,
        format: function (v) { return v < speeds.length ? fmtProg(speeds[v]) : "Intervals"; },
        onchange: function (v) {
          var was = bt.interval(settings.p), on = v == speeds.length;
          if (on) { if (!was) { settings.bp = settings.p; settings.p = settings.iv || bt.IV; } }
          else {
            settings.p = bt.withAlt(speeds[v], bt.alt(was ? settings.bp : settings.p));
            // (and the police test sets the course to 15m)
            if (bt.isPolice(settings.p)) settings.m = 15;
            if (m.Course) m.Course.value = courses.indexOf(settings.m);
          }
          storage.writeJSON(SETTINGS, settings);
          require("beeptest.sync").state();
          if (!was != !on) again(1);
        }
      },
      "Course": {
        value: courses.indexOf(settings.m),
        min: 0, max: courses.length - 1,
        format: function (v) { return courses[v] + "m"; },
        // the police test is on 15m only: another course, the standard speeds
        onchange: function (v) {
          settings.m = courses[v];
          if (bt.isPolice(settings.p) && settings.m != 15) { settings.p = bt.withAlt(0, bt.alt(settings.p)); m.Mode.value = 0; }
          storage.writeJSON(SETTINGS, settings);
          require("beeptest.sync").state();
        }
      },
      // after each new level, a few levels back for part of one (how many
      // and how long is set on the phone, and stays as it is)
      "Alternating": {
        value: !!bt.alt(settings.p),
        onchange: function (v) { settings.p = bt.withAlt(settings.p, v ? settings.al || bt.ALT : undefined); storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state(); }
      },
      "GPS speed": {
        value: !!settings.gps,
        onchange: function (v) { settings.gps = v; storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state(); }
      },
      // on a treadmill: no turns (Auto stop doesn't apply), the incline shown
      "Treadmill": {
        // (the incline's options, set on the phone, stay as they are)
        value: !!onTm(),
        onchange: function (v) { settings.tm = bt.tmSet(settings.tm) & ~bt.TM_ON | (v ? bt.TM_ON : 0); storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state(); again(5); }
      },
      // the seconds from a tap to the start, set on the phone too
      "Countdown": {
        value: bt.cdSet(settings.cd),
        min: 1, max: bt.MAX_CD,
        format: function (v) { return v + "s"; },
        onchange: function (v) { settings.cd = v; storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state(); }
      },
      "Results": showHistory,
      "Exit": function () { load(); }
    };
    // turn detection: off, warnings only (1), or stop after so many
    // beeps missed (2 to 6: 1 to 5), in a row or in the whole test. Not
    // on a treadmill (no turns), and Count late only with it on. Nor for
    // intervals, which have no speeds or course either.
    if (iv) ["Course", "Alternating", "Treadmill"].forEach(function (k) { delete m[k]; });
    else if (!onTm()) {
      var after = {
        "Auto stop": {
          value: autoStop(),
          min: 0, max: 6,
          format: function (v) { return v == 0 ? "Off" : v == 1 ? "Warn only" : v - 1 + " late"; },
          onchange: function (v) {
            var was = autoStop();
            if (v == 0) { settings.miss = 0; delete settings.mw; }
            else if (v == 1) { settings.miss = bt.misses(settings.miss) || bt.MISS; settings.mw = true; }
            else { settings.miss = v - 1; delete settings.mw; }
            storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state();
            if (!was != !v) again(6);
          }
        }
      };
      if (autoStop()) after["Count late"] = {
        value: !!settings.mt,
        format: function (v) { return v ? "Whole test" : "In a row"; },
        onchange: function (v) { if (v) settings.mt = true; else delete settings.mt; storage.writeJSON(SETTINGS, settings); require("beeptest.sync").state(); }
      };
      // (in their place, before Countdown)
      var rest = { "Countdown": m.Countdown, "Results": m.Results, "Exit": m.Exit };
      delete m.Countdown; delete m.Results; delete m.Exit;
      for (var k in after) m[k] = after[k];
      for (k in rest) m[k] = rest[k];
    }
  }
  E.showMenu(m);
}

// The Auto stop menu's value: 0 off, 1 warnings only, 2 to 6 stop after 1 to 5
function autoStop() {
  var n = bt.misses(settings.miss);
  return n == 0 ? 0 : settings.mw ? 1 : n + 1;
}

// ---------- results ----------
function showResult(res, back) {
  setScreen("result", { btn: back, touch: back });
  var R = Bangle.appRect, cx = R.x + R.w / 2;
  g.setFontAlign(0, -1).setFont("6x8").drawString(new Date(res.t).toString().substr(0, 21), cx, R.y + 2);
  // an edited score (from the phone) with the recorded one under it
  var ed = res.el !== undefined;
  var sc = fmtScore(res);
  g.setFont("Vector", sc.length > 6 ? 32 : 40).drawString(sc, cx, R.y + 14); // ("12.12+10")
  var iv = bt.interval(res.p);
  g.setFont("6x8").drawString(iv ? (sc == 1 ? "interval" : "intervals") + " done" : (ed ? "* recorded " + fmtRecorded(res) : res.late ? "stopped: " + res.late + " late" : res.tm ? "on a treadmill" : "level . shuttle") + "  (" + (res.m || 20) + "m)", cx, R.y + 56);
  g.setFont("6x8", 2);
  g.drawString((iv ? "" : (ed && res.ed !== undefined ? res.ed : res.d) + "m  ") + fmtTime(res.dur), cx, R.y + 76);
  g.drawString("HR " + (res.avg || "--") + " / " + (res.max || "--"), cx, R.y + 100);
  g.setFont("6x8").drawString("avg / max bpm", cx, R.y + 118);
  g.drawString(fmtSpeeds(res.p || 0), cx, R.y + 136);
}

// A Results item: it keeps only where its result is, not the history
// (30 results, each maybe with a custom table's string, would stay in RAM
// while the list shows)
function entryItem(i, f) { return function () { showEntry(i, f); }; }

function showHistory() {
  view = "menu";
  menuOf = "history";
  var hist = storage.readJSON(HISTORY, 1) || [];
  var m = { "": { title: "Results", back: showMenu } };
  if (!hist.length) m["No results yet"] = function () {};
  hist.forEach(function (res, i) {
    var d = new Date(res.t);
    var label = d.getDate() + "/" + (d.getMonth() + 1) + " " + fmtCourse(res) + " " + fmtScore(res);
    while (m[label]) label += " "; // same day, course and result: keep both
    m[label] = entryItem(i, res.f);
  });
  E.showMenu(m);
}

/* Where a result is in the history: by its log's file name f when it has
   one (the phone may have deleted others since the list was shown, which
   moves it), else at index i if it's still the same result. -1 if gone. */
function findEntry(hist, i, f, res) {
  if (f) {
    for (var j = 0; j < hist.length; j++) if (hist[j] && hist[j].f == f) return j;
    return -1;
  }
  return hist[i] && (!res || JSON.stringify(hist[i]) == JSON.stringify(res)) ? i : -1;
}

function showEntry(i, f) {
  var hist = storage.readJSON(HISTORY, 1) || [];
  i = findEntry(hist, i, f);
  var res = hist[i];
  hist = undefined; // (the menus below keep this scope: only res, not all 30)
  if (!res) return showHistory();
  showResult(res, function () {
    view = "menu";
    menuOf = "entry";
    E.showMenu({
      "": { title: fmtScore(res), back: showHistory },
      "Show again": function () { showEntry(i, res.f); },
      "Delete": function () {
        E.showPrompt("Delete result and HR log?").then(function (ok) {
          if (ok) {
            // The history as it is now: the phone may have changed it
            // since (beeptest-sync), and writing back the copy read
            // above would bring back what it deleted
            var cur = storage.readJSON(HISTORY, 1) || [];
            var j = findEntry(cur, i, res.f, res);
            if (j >= 0) {
              cur.splice(j, 1);
              storage.writeJSON(HISTORY, cur);
            }
            if (res.f) {
              storage.open(res.f, "r").erase();
              require("beeptest.sync").deleted(res.f); // so the phone deletes it too
            }
            require("beeptest.sync").state();
          }
          showHistory();
        });
      }
    });
  });
}

// The settings the menu shows, as text: all but sn, which names the phone's
// last change (sync.js)
function shownSettings() {
  var s = Object.assign({}, settings);
  delete s.sn;
  return JSON.stringify(s);
}

// The phone app changed the course, speeds or GPS setting, or a result's
// score (sync.js): the start screen shows them (its "Last:" line), and so
// do the menu's items and the Results list, if they're showing
Bangle.on("beeptest", function (e) {
  if (e.type != "settings" && e.type != "edit") return;
  var was = shownSettings();
  if (e.type == "settings") readSettings();
  if (view == "ready") showReady();
  else if (view == "menu" && !bt.active()) {
    // (only when they changed: the phone sends them again unchanged)
    if (menuOf == "main" && e.type == "settings" && shownSettings() != was) showMenu();
    else if (menuOf == "history" && e.type == "edit") showHistory();
  }
});

g.clear();
Bangle.loadWidgets();
if (WIDGETS.beeptest) WIDGETS.beeptest.inApp = true; // tapping it here does nothing
Bangle.drawWidgets();
showReady();
