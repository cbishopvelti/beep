/* The app's screens and menus (app.js): tap to start, the short press
   menus before and during a test, stop and cancel, the result screen.
   Run: node tests/run.js tests/ui.test.js -v */
const { test, assert } = require("./harness");
const { BT, timeAt, startAgo, spyMenu, menuItems, spyDraw, captureButton, press, tap, swipe, TABLES } = require("./helpers");

/* Open the app with the menu and button spies in place */
async function open(h) {
  await h.load("beeptest.app.js");
  spyMenu(h);
  captureButton(h);
  h.tx("showReady()"); // set the screen up again so its button watch is captured
}

test("start screen: course and Tap to start, no button hints", async h => {
  await h.load("beeptest.app.js");
  spyDraw(h);
  h.tx("showReady()");
  assert.eq(h.eval("view"), "ready");
  const drawn = h.eval("DRAWN");
  for (const s of ["Beep Test", "20m", "Tap to start"]) assert(drawn.includes(s), `drew ${s}: ${drawn}`);
  assert(!drawn.some(s => /BTN/.test(s)), "no BTN hint: " + drawn);
});

test("tap starts a 3 s countdown, then the test", async h => {
  await open(h);
  tap(h);
  assert.eq(h.eval("view"), "countdown");
  // the engine counts down to a start 3 s ahead (as for a start from the phone)
  assert.near(h.eval(`${BT}.status().t`), -3, 0.01, "not started yet");
  await h.wait(2900);
  assert.eq(h.eval("view"), "countdown", "still counting at 2.9 s");
  await h.wait(200);
  assert.eq(h.eval("view"), "run");
  assert.eq(h.eval(`${BT}.status().m`), 20);
});

test("Countdown: 3 s at first, 1 to 60 in the menu, remembered and used, and shown on the screen", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Countdown.value,MENU.Countdown.min,MENU.Countdown.max,MENU.Countdown.format(12)]"), [3, 1, 60, "12s"]);
  h.tx("MENU.Countdown.onchange(12)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").cd'), 12);
  await h.load("beeptest.app.js");
  spyDraw(h);
  tap(h);
  assert.near(h.eval(`${BT}.status().t`), -12, 0.05);
  assert(h.eval("DRAWN").map(String).includes("12"), "drawn: " + h.eval("DRAWN"));
  await h.wait(11800);
  assert.eq(h.eval("view"), "countdown");
  await h.wait(300);
  assert.eq(h.eval("view"), "run");
});

test("button on the start screen opens the menu and never starts a test", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("view"), "menu");
  assert.eq(menuItems(h), ["Start test", "Mode", "Course", "Alternating", "GPS speed", "Treadmill", "Auto stop", "Count late", "Countdown", "Results", "Exit"]);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.eval("MENU.Course.format(MENU.Course.value)"), "20m");
  assert.eq(h.eval("MENU.Course.max"), 1, "only 20m and 15m");
  assert.eq(h.eval('MENU["GPS speed"].value'), false, "GPS off by default");
});

test("a long hold doesn't open the menu (the firmware goes to the clock)", async h => {
  await open(h);
  press(h, 1500);
  assert.eq(h.eval("view"), "ready");
});

/* Wait (up to 2.5 s) for a load() to bring the clock up */
async function atClock(h) {
  for (let i = 0; i < 50 && h.eval("global.__FILE__") === "beeptest.app.js"; i++) await h.wait(50);
  return h.eval("global.__FILE__") !== "beeptest.app.js";
}

test("swipe right on the start screen goes to the clock, without starting", async h => {
  await h.load("beeptest.app.js");
  swipe(h, -1);
  await h.wait(300);
  assert.eq(h.eval("view"), "ready", "a left swipe does nothing");
  swipe(h, 1);
  assert(await atClock(h), "at the clock");
  assert(!h.eval(`${BT}.active()`), "no test started");
});

test("swipe right during a test goes to the clock, and the test keeps running", async h => {
  startAgo(h, 20, timeAt(h, 20, 3, 2));
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "run");
  swipe(h, -1);
  await h.wait(300);
  assert.eq(h.eval("view"), "run", "a left swipe does nothing");
  swipe(h, 1);
  assert(await atClock(h), "at the clock");
  assert(h.eval(`${BT}.active()`), "still running");
});

test("swipe right during the countdown goes to the clock, and no test starts", async h => {
  await open(h);
  tap(h);
  assert.eq(h.eval("view"), "countdown");
  swipe(h, 1);
  assert(await atClock(h), "at the clock");
  await h.wait(3500);
  assert(!h.eval(`${BT}.active()`), "no test started");
});

test("swipe right on the result screen after a test goes to the clock", async h => {
  startAgo(h, 20, timeAt(h, 20, 3, 2) + 1);
  await open(h);
  press(h, 150);
  h.tx('MENU["Stop & save"]()');
  assert.eq(h.eval("view"), "result");
  swipe(h, -1);
  await h.wait(300);
  assert.eq(h.eval("view"), "result", "a left swipe does nothing");
  swipe(h, 1);
  assert(await atClock(h), "at the clock");
  assert(!h.eval(`${BT}.active()`), "the test was saved and stopped");
});

test("swipe right on a past result from Results goes to the clock", async h => {
  startAgo(h, 20, timeAt(h, 20, 3, 1) + 1);
  h.tx(`${BT}.stop(false)`);
  await open(h);
  press(h, 150);
  h.tx("MENU.Results()");
  h.tx(`MENU[${JSON.stringify(menuItems(h)[0])}]()`);
  assert.eq(h.eval("view"), "result");
  swipe(h, 1);
  assert(await atClock(h), "at the clock");
});

test("course, speeds and GPS choices are remembered and used", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("MENU.Mode.value"), 0, "standard speeds by default");
  // in order of speed, not of p: 8.5, 9 (p 4) before 8.5, 9.5 (p 2)
  assert.eq(h.eval("[0,1,2,3,4,5].map(MENU.Mode.format)"), ["8, 9", "8, 8.5", "8.5, 9", "8.5, 9.5", "Police 15m", "Police doc"]);
  assert.eq(h.eval("MENU.Mode.max"), 6);
  h.tx('MENU.Course.onchange(1);MENU.Mode.onchange(3);MENU["GPS speed"].onchange(true)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 2, gps: true });
  await h.load("beeptest.app.js");
  spyDraw(h);
  h.tx("showReady()");
  assert(h.eval("DRAWN").includes("8.5, 9.5, 10.0... km/h"), "start screen shows the speeds: " + h.eval("DRAWN"));
  spyMenu(h);
  h.tx("showMenu()");
  assert.eq(h.eval("MENU.Course.format(MENU.Course.value)"), "15m");
  assert.eq(h.eval("MENU.Mode.format(MENU.Mode.value)"), "8.5, 9.5");
  h.tx('MENU["Start test"]()');
  await h.wait(3100);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().gps,${BT}.status().p,${BT}.status().speed]`), [15, true, 2, 8.5]);
  assert.eq(h.eval("GPS_USERS"), { beeptest: 1 });
});

test("Auto stop: 2 late by default, Off, Warn only or 1 to 5 in the menu, remembered and used; the running screen says LATE; the result says it stopped", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval('[MENU["Auto stop"].value,MENU["Auto stop"].min,MENU["Auto stop"].max]'), [3, 0, 6]);
  assert.eq(h.eval('[0,1,2,3,6].map(MENU["Auto stop"].format)'), ["Off", "Warn only", "1 late", "2 late", "5 late"]);
  h.tx('MENU["Auto stop"].onchange(4)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").miss'), 3);
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("showMenu()");
  assert.eq(h.eval('MENU["Auto stop"].value'), 4);
  h.tx('MENU["Start test"]()');
  await h.wait(3100);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 3);
  assert.eq(h.eval("MAG_USERS"), { beeptest: 1 });
  // a beep missed: the line under the bars says so, in place of the course
  h.tx(`${BT}.status=(function(o){return function(){var s=o();s.turn={of:3,x:1,ok:true};return s}})(${BT}.status)`);
  spyDraw(h);
  h.tx("drawRun()");
  assert(h.eval("DRAWN").some(d => /^LATE 1\/3  \d+\.\ds$/.test(d)), "LATE 1/3: " + h.eval("DRAWN"));
  h.tx("showResult({t:Date.now(),m:20,p:0,l:4,s:2,d:500,dur:260,max:0,avg:0,late:3},showReady)");
  assert(h.eval("DRAWN").includes("stopped: 3 late  (20m)"), h.eval("DRAWN"));
  h.tx(`${BT}.cancel()`);
  // Off: no compass
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{miss:0})');
  await h.load("beeptest.app.js");
  h.tx("startCountdown()");
  await h.wait(3100);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 0);
  assert.eq(h.eval("MAG_USERS"), {});
});

test("Auto stop: Warn only and Count late in the test, remembered and passed to the test; LATE without a limit when warning only", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval('[MENU["Count late"].value,MENU["Count late"].format(false),MENU["Count late"].format(true)]'), [false, "In a row", "Whole test"]);
  h.tx('MENU["Count late"].onchange(true)');
  h.tx('MENU["Auto stop"].onchange(1)');
  assert.eq(h.eval('(function(s){return [s.miss,s.mw,s.mt]})(require("Storage").readJSON("beeptest.settings.json"))'), [2, true, true]);
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("showMenu()");
  assert.eq(h.eval('[MENU["Auto stop"].value,MENU["Count late"].value]'), [1, true]);
  h.tx('MENU["Start test"]()');
  await h.wait(3100);
  assert.eq(h.eval('(function(s){return [s.ms,s.mw,s.mt]})(require("Storage").readJSON("beeptest.state.json",1))'), [2, 1, 1]);
  h.tx(`${BT}.status=(function(o){return function(){var s=o();s.turn={of:2,x:3,ok:true,mw:true};return s}})(${BT}.status)`);
  spyDraw(h);
  h.tx("drawRun()");
  assert(h.eval("DRAWN").some(d => /^LATE 3  \d+\.\ds$/.test(d)), "LATE 3: " + h.eval("DRAWN"));
  h.tx(`${BT}.cancel()`);
  // back to a number: no longer warnings only
  h.tx("showMenu()");
  h.tx('MENU["Auto stop"].onchange(3)');
  assert.eq(h.eval('(function(s){return [s.miss,s.mw]})(require("Storage").readJSON("beeptest.settings.json"))'), [2, undefined]);
  h.tx('MENU["Auto stop"].onchange(0)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").miss'), 0);
});

test("the menu: Auto stop and Count late hidden on a treadmill, Count late with Auto stop off; built again as they change, and when the phone changes a setting", async h => {
  await open(h);
  press(h, 150);
  const items = ["Start test", "Mode", "Course", "Alternating", "GPS speed", "Treadmill"];
  h.tx('MENU["Auto stop"].onchange(0)');
  await h.wait(100);
  assert.eq(menuItems(h), items.concat(["Auto stop", "Countdown", "Results", "Exit"]), "no Count late with Auto stop off");
  assert.eq(h.eval("MENU[''].selected"), 6, "Auto stop still chosen");
  h.tx('MENU["Auto stop"].onchange(3)');
  await h.wait(100);
  assert.eq(menuItems(h), items.concat(["Auto stop", "Count late", "Countdown", "Results", "Exit"]));
  h.tx('MENU.Treadmill.onchange(true)');
  await h.wait(100);
  assert.eq(menuItems(h), items.concat(["Countdown", "Results", "Exit"]), "nothing to see turns on a treadmill");
  assert.eq(h.eval("MENU[''].selected"), 5, "Treadmill still chosen");
  // the phone turns it off: the menu shows it at once
  await h.connect();
  await h.gb({ t: "beeptest-set", tm: 6, m: 15 });
  await h.wait(100);
  assert.eq(h.eval("view"), "menu");
  assert.eq(menuItems(h), items.concat(["Auto stop", "Count late", "Countdown", "Results", "Exit"]));
  assert.eq([h.eval("MENU.Treadmill.value"), h.eval("MENU.Course.format(MENU.Course.value)")], [false, "15m"]);
});

test("Treadmill: off by default, remembered; the start screen says it, the countdown says level 1's speed and incline, the running screen the incline and the next level's on its last shuttle; no compass; the result says so", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval('MENU.Treadmill.value'), false);
  h.tx('MENU.Treadmill.onchange(true)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").tm'), 7, "on, with braking and air until the phone says");
  await h.load("beeptest.app.js");
  spyMenu(h);
  spyDraw(h);
  h.tx("showReady()");
  assert(h.eval("DRAWN").includes("Treadmill"), h.eval("DRAWN"));
  h.tx("showMenu()");
  assert.eq(h.eval('MENU.Treadmill.value'), true);
  h.tx('MENU["Start test"]()');
  await h.wait(100);
  h.tx("DRAWN=[];drawRun()");
  assert(h.eval("DRAWN").includes("8.0km/h 2.7%"), "countdown: " + h.eval("DRAWN"));
  await h.wait(3100);
  const st = h.eval('require("Storage").readJSON("beeptest.state.json",1)');
  assert.eq([st.tm, st.ms], [7, 0], "Auto stop 2 (the default) is off on a treadmill");
  assert.eq(h.eval("MAG_USERS"), {});
  h.tx("DRAWN=[];drawRun()");
  assert(h.eval("DRAWN").includes("2.7% incline"), "running: " + h.eval("DRAWN"));
  assert(h.eval("DRAWN").some(d => /^0:0\d  0m$/.test(d)), "the distance by the time: " + h.eval("DRAWN"));
  // the level's last shuttle: what to set for the next one
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{tm:true,start:Date.now()-${Math.round(timeAt(h, 20, 1, 6) * 1000 + 500)}})`);
  h.tx("DRAWN=[];drawRun()");
  assert(h.eval("DRAWN").some(d => /^NEXT 9\.0km\/h 3\.4% \ds$/.test(d)), "next: " + h.eval("DRAWN"));
  assert(h.eval("DRAWN").includes("2.7% incline"), h.eval("DRAWN"));
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq(res.tm, 7);
  h.tx("DRAWN=[]");
  h.tx(`showResult(${JSON.stringify(res)},showReady)`);
  assert(h.eval("DRAWN").includes("on a treadmill  (20m)"), h.eval("DRAWN"));
  h.tx("showReady()");
  assert(h.eval("DRAWN").includes("Last: 1.6 (20m tm)"), h.eval("DRAWN"));
  // the phone's options: neither braking nor air, the restart's alone
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{tm:1})');
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("startCountdown()");
  await h.wait(100);
  spyDraw(h);
  h.tx("drawRun()");
  assert(h.eval("DRAWN").includes("8.0km/h 1.3%"), "countdown: " + h.eval("DRAWN"));
  h.tx(`${BT}.cancel()`);
  // off in the menu keeps the options
  h.tx("showMenu()");
  h.tx('MENU.Treadmill.onchange(false)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").tm'), 0);
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{tm:5})');
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("showMenu()");
  h.tx('MENU.Treadmill.onchange(false)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").tm'), 4);
  // a fixed 2.5% and a weight from the phone: the countdown says it, and the menu keeps both
  const fixed = 7 + 8 * 26 + 2048 * 80;
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",{tm:${fixed}})`);
  await h.load("beeptest.app.js");
  spyMenu(h);
  h.tx("startCountdown()");
  await h.wait(100);
  spyDraw(h);
  h.tx("drawRun()");
  assert(h.eval("DRAWN").includes("8.0km/h 2.5%"), "countdown: " + h.eval("DRAWN"));
  h.tx(`${BT}.cancel()`);
  h.tx("showMenu()");
  h.tx('MENU.Treadmill.onchange(false)');
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json").tm'), fixed - 1);
  assert.eq(h.errors, []);
});

test("button during the countdown cancels it", async h => {
  await open(h);
  tap(h);
  await h.wait(2000);
  press(h, 150);
  assert.eq(h.eval("view"), "ready");
  await h.wait(5000);
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.eval("HRM_USERS"), {}, "HRM warm-up off again");
});

test("during a test the button opens a different menu", async h => {
  startAgo(h, 20, 30);
  await open(h); // goes straight to the running screen
  assert.eq(h.eval("view"), "run");
  press(h, 150);
  assert.eq(menuItems(h), ["Back to test", "Stop & save", "Cancel test"]);
  h.tx('MENU["Back to test"]()');
  assert.eq(h.eval("view"), "run");
  assert(h.eval(`${BT}.active()`));
});

test("Stop & save counts from the button press, not the menu choice", async h => {
  startAgo(h, 20, timeAt(h, 20, 5, 3) + 1);
  await open(h);
  press(h, 150);
  await h.wait(20000); // more than a shuttle later
  h.tx('MENU["Stop & save"]()');
  assert.eq(h.eval("view"), "result");
  const r = h.eval('require("Storage").readJSON("beeptest.json")[0]');
  assert.eq([r.l, r.s], [5, 3]);
});

test("Cancel, then No: Stop & save still counts from the first press", async h => {
  startAgo(h, 20, timeAt(h, 20, 5, 3) + 1);
  await open(h);
  h.tx("global.PROMPT=null;E.showPrompt=function(q){PROMPT=q;return Promise.resolve(false)}");
  press(h, 150);
  await h.wait(12000);
  h.tx('MENU["Cancel test"]()');
  await h.wait(100);
  assert.eq(menuItems(h), ["Back to test", "Stop & save", "Cancel test"]);
  await h.wait(12000);
  h.tx('MENU["Stop & save"]()');
  const r = h.eval('require("Storage").readJSON("beeptest.json")[0]');
  assert.eq([r.l, r.s], [5, 3]);
});

test("Cancel test asks first, then discards the run", async h => {
  startAgo(h, 20, 40);
  await open(h);
  h.tx("global.PROMPT=null;E.showPrompt=function(q){PROMPT=q;return Promise.resolve(true)}");
  press(h, 150);
  h.tx('MENU["Cancel test"]()');
  await h.wait(100);
  assert(/Cancel/.test(h.eval("PROMPT")), "asked: " + h.eval("PROMPT"));
  assert.eq(h.eval("view"), "ready");
  assert(!h.eval(`${BT}.active()`));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.json",1)||[]'), []);
});

test("running screen: level, shuttle, HR, km/h, distance; GPS only when on", async h => {
  startAgo(h, 20, timeAt(h, 20, 7, 4) + 2);
  await h.load("beeptest.app.js");
  h.tx('Bangle.emit("HRM",{bpm:164,confidence:90})');
  spyDraw(h);
  await h.wait(300);
  let drawn = h.eval("DRAWN");
  for (const s of ["7", "5/10", "164", "11.5", "km/h", "1100m"]) assert(drawn.includes(s), `drew ${s}: ${drawn}`);
  assert(!drawn.some(s => /GPS|BTN/.test(s)), "no GPS row or hint: " + drawn);
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{gps:true})`);
  h.tx('Bangle.emit("GPS",{fix:1,speed:8.4,lat:51.5,lon:-0.1})');
  await h.load("beeptest.app.js");
  h.tx('Bangle.emit("GPS",{fix:1,speed:8.4,lat:51.5,lon:-0.1})');
  spyDraw(h);
  await h.wait(300);
  drawn = h.eval("DRAWN");
  assert(drawn.includes("GPS 8.4 km/h"), "GPS speed: " + drawn);
});

test("running screen: a shuttle bar and a level bar, in two colours", async h => {
  startAgo(h, 20, timeAt(h, 20, 7, 4) + 2); // 2 s into shuttle 5 of 10 at level 7
  await h.load("beeptest.app.js");
  h.tx("BARS=[];bar=function(x1,y1,x2,y2,a,b,c){BARS.push([a,b,c])};drawRun()");
  const [sh, lv] = h.eval("BARS");
  const dur = h.eval(`${BT}.shuttleTime(20,7)`);
  // 7+8+8+9+9+10 shuttles in levels 1 to 6 and 4 of level 7: 55 run, an odd
  // number, so this shuttle's bar is emptying (what is left of it is filled)
  assert.eq(h.eval(`${BT}.status().total`), 55);
  assert.eq(h.eval(`${BT}.shuttles(20).slice(0,6)`), [7, 8, 8, 9, 9, 10]);
  assert.near(sh[0], 2 / dur, 0.02, "shuttle bar from");
  assert.eq(sh[1], 1, "shuttle bar to");
  assert.eq(lv[0], 0, "level bar from");
  assert.near(lv[1], (4 + 2 / dur) / 10, 0.02, "level bar");
  assert(sh[2] != lv[2], "different colours");
});

test("running screen: the shuttle bar fills over one shuttle and empties over the next", async h => {
  const at = async (shuttle, into) => {
    h.tx(`${BT}.cancel()`);
    startAgo(h, 20, timeAt(h, 20, 1, shuttle) + into);
    await h.load("beeptest.app.js");
    h.tx("BARS=[];bar=function(x1,y1,x2,y2,a,b,c){BARS.push([a,b,c])};drawRun()");
    return h.eval("BARS")[0];
  };
  const dur = h.eval(`${BT}.shuttleTime(20,1)`); // 9 s
  // the first shuttle of the test (none run yet): it fills from the left
  let b = await at(0, 3);
  assert.eq(b[0], 0);
  assert.near(b[1], 3 / dur, 0.02, "filling");
  // the second: full at its buzz, then it empties from the left, to nothing at the next
  b = await at(1, 0.2);
  assert.near(b[0], 0.2 / dur, 0.02, "full at the buzz");
  assert.eq(b[1], 1);
  b = await at(1, 6);
  assert.near(b[0], 6 / dur, 0.02, "emptying");
  assert.eq(b[1], 1);
  // the third fills again
  b = await at(2, 6);
  assert.eq(b[0], 0);
  assert.near(b[1], 6 / dur, 0.02, "filling again");
});

test("result screen after a test, tap goes back to the start screen", async h => {
  startAgo(h, 15, timeAt(h, 15, 4, 6) + 1);
  await open(h);
  spyDraw(h);
  press(h, 150);
  h.tx('MENU["Stop & save"]()');
  const drawn = h.eval("DRAWN");
  assert(drawn.includes("4.6"), "result: " + drawn);
  assert(drawn.some(s => /level \. shuttle +\(15m\)/.test(s)), "course: " + drawn);
  assert(!drawn.some(s => /VO2/.test(s)), "no VO2max: " + drawn);
  tap(h);
  assert.eq(h.eval("view"), "ready");
});

test("Results lists past tests", async h => {
  startAgo(h, 20, timeAt(h, 20, 3, 1) + 1);
  h.tx(`${BT}.stop(false)`);
  await open(h);
  press(h, 150);
  h.tx("MENU.Results()");
  const items = menuItems(h);
  assert.eq(items.length, 1);
  assert(/ 20m 3\.1$/.test(items[0]), items[0]);
});

test("Results: two tests the same day with the same result are both listed", async h => {
  for (const ago of [600, 300]) {
    startAgo(h, 20, ago);
    h.tx(`${BT}.stop(false,2)`); // 0.0 both times
  }
  await open(h);
  press(h, 150);
  h.tx("MENU.Results()");
  assert.eq(menuItems(h).length, 2, JSON.stringify(menuItems(h)));
});

test("the countdown has no button hint", async h => {
  await open(h);
  spyDraw(h);
  tap(h);
  await h.wait(1100);
  const drawn = h.eval("DRAWN");
  assert(drawn.includes("Get ready 20m"), "countdown: " + drawn);
  assert(!drawn.some(s => /BTN/.test(s)), "no BTN hint: " + drawn);
});

test("the watch locks as usual during a test, and redraws less when locked", async h => {
  const before = h.eval("Bangle.getOptions().lockTimeout");
  startAgo(h, 20, 30);
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "run");
  assert.eq(h.eval("Bangle.getOptions().lockTimeout"), before, "lock timeout left alone");
  h.tx("global.N=0;(function(o){global.drawRun=function(){N++;return o()}})(drawRun)");
  const draws = async () => {
    h.tx("showRun();N=0");
    await h.wait(4000);
    return h.eval("N");
  };
  h.tx("Bangle.setLocked(false)");
  const unlocked = await draws();
  h.tx("Bangle.setLocked(true)");
  const locked = await draws();
  assert(unlocked >= 14 && locked <= 5, `draws in 4 s: ${unlocked} unlocked, ${locked} locked`);
});

// ---------- any course, custom speeds (set on the phone) ----------

const CUSTOM = { m: 18, cm: 18, p: [8.5, 0.25], cp: [8.5, 0.25] };

test("menu: Course offers the custom course after 20m and 15m, Mode the custom speeds after the presets", async h => {
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",${JSON.stringify(CUSTOM)})`);
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Course.max,MENU.Course.value,MENU.Course.format(MENU.Course.value)]"), [2, 2, "18m"]);
  assert.eq(h.eval("[0,1,2].map(MENU.Course.format)"), ["20m", "15m", "18m"]);
  assert.eq(h.eval("[MENU.Mode.max,MENU.Mode.value]"), [7, 6]);
  assert.eq(h.eval("[0,1,2,3,4,5,6].map(MENU.Mode.format)"), ["8, 9", "8, 8.5", "8.5, 9", "8.5, 9.5", "Police 15m", "Police doc", "8.5 +0.25"]);
  // a standard course and speeds chosen: the custom ones stay on offer
  h.tx("MENU.Course.onchange(0);MENU.Mode.onchange(1)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, cm: 18, p: 1, cp: [8.5, 0.25] });
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Course.max,MENU.Course.value,MENU.Mode.max,MENU.Mode.value]"), [2, 0, 7, 1]);
  h.tx("MENU.Course.onchange(2);MENU.Mode.onchange(6)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), CUSTOM);
});

test("menu: no custom course or speeds until the phone sets them", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:15,p:2,cm:20,cp:[99,0]})');
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Course.max,MENU.Mode.max]"), [1, 6]);
});

test("a custom course and speeds: the start screen, countdown, running screen and result say them", async h => {
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",${JSON.stringify(CUSTOM)})`);
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  let drawn = h.eval("DRAWN");
  for (const s of ["18m", "8.5, 8.75, 9.0... km/h"]) assert(drawn.includes(s), `start screen: ${s}: ${drawn}`);
  tap(h);
  drawn = h.eval("DRAWN");
  for (const s of ["Get ready 18m", "3"]) assert(drawn.includes(s), `countdown: ${s}: ${drawn}`);
  await h.wait(1000);
  assert(h.eval("DRAWN").includes("2"), "the next second");
  await h.wait(2100 + 1000 * h.eval(`${BT}.shuttleTime(18,1,[8.5,0.25])`));
  assert.eq(h.eval("view"), "run");
  h.tx("DRAWN=[];drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["1", "2/8", "8.5", "18m", "18m"]) assert(drawn.includes(s), `running: ${s}: ${drawn}`);
  h.tx(`${BT}.cancel()`);
  startAgo(h, 18, timeAt(h, 18, 2, 1, "[8.5,0.25]") + 1, { p: "[8.5,0.25]" });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  assert(h.eval("DRAWN").includes("8.75"), "level 2's 8.75 km/h: " + h.eval("DRAWN"));
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  drawn = h.eval("DRAWN");
  assert(drawn.some(s => /level \. shuttle +\(18m\)/.test(s)), "result: " + drawn);
  assert(drawn.includes("8.5, 8.75, 9.0... km/h"), "result's speeds: " + drawn);
});

// ---------- 8.5, 9.0, 9.5... (p 4) ----------

test("menu: 8.5, 9 is third in Mode, between 8, 8.5 and 8.5, 9.5, and any course keeps it", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("MENU.Mode.format(2)"), "8.5, 9");
  h.tx("MENU.Mode.value=2;MENU.Mode.onchange(2)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, p: 4 });
  h.tx("MENU.Course.value=1;MENU.Course.onchange(1)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 4 }, "15m keeps it");
  assert.eq(h.eval("[MENU.Mode.value,MENU.Mode.format(MENU.Mode.value)]"), [2, "8.5, 9"]);
  // what the menu opens with next time, and with custom speeds after the police test
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:18,cm:18,p:4,cp:[8.5,0.25]})');
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Course.format(MENU.Course.value),MENU.Mode.value,MENU.Mode.format(MENU.Mode.value),MENU.Mode.max]"),
    ["18m", 2, "8.5, 9", 7]);
  h.tx("MENU.Mode.value=1;MENU.Mode.onchange(1);MENU.Mode.value=2;MENU.Mode.onchange(2)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 18, cm: 18, p: 4, cp: [8.5, 0.25] });
});

test("8.5, 9.0, 9.5...: the start screen, countdown, running screen, result and Results say it", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:4})');
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  let drawn = h.eval("DRAWN");
  for (const s of ["20m", "8.5, 9.0, 9.5... km/h"]) assert(drawn.includes(s), `start screen: ${s}: ${drawn}`);
  tap(h);
  drawn = h.eval("DRAWN");
  for (const s of ["Get ready 20m", "8.5, 9.0, 9.5... km/h"]) assert(drawn.includes(s), `countdown: ${s}: ${drawn}`);
  await h.wait(3100 + 1000 * 20 * 3.6 / 8.5);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().p]`), [20, 4]);
  h.tx("DRAWN=[];drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["1", "2/8", "8.5", "km/h", "20m"]) assert(drawn.includes(s), `running, level 1: ${s}: ${drawn}`);
  h.tx(`${BT}.cancel()`);
  // level 3 (9.5 km/h, 8 shuttles of 7.58 s on 20m)
  startAgo(h, 20, timeAt(h, 20, 3, 2, 4) + 1, { p: 4 });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["3", "3/8", "9.5", (8 + 8 + 2) * 20 + "m"]) assert(drawn.includes(s), `running, level 3: ${s}: ${drawn}`);
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  drawn = h.eval("DRAWN");
  assert(drawn.includes("3.2"), "result: " + drawn);
  assert(drawn.some(s => /level \. shuttle +\(20m\)/.test(s)), "result's course: " + drawn);
  assert(drawn.includes("8.5, 9.0, 9.5... km/h"), "result's speeds: " + drawn);
  tap(h);
  drawn = h.eval("DRAWN");
  assert(drawn.includes("Last: 3.2 (20m)"), "start screen: " + drawn);
  press(h, 150);
  h.tx("MENU.Results()");
  assert(/ 20m 3\.2$/.test(menuItems(h)[0]), menuItems(h)[0]);
});

// ---------- the UK police 15 m test ----------

test("menu: Mode offers the police test, which sets Course to 15m; another course goes back to the standard speeds", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("MENU.Mode.format(4)"), "Police 15m");
  // the name and the value side by side in the menu's font, inside its row's margins
  assert(h.eval('g.setFont("12x20").stringWidth("Mode")+g.stringWidth("Police 15m")') <= 176 - 12, "fits the menu's row");
  h.tx("MENU.Mode.value=4;MENU.Mode.onchange(4)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 3 });
  assert.eq(h.eval("[MENU.Course.value,MENU.Course.format(MENU.Course.value)]"), [1, "15m"], "Course shows 15m");
  // another course: the standard speeds (never the police test on 20m)
  h.tx("MENU.Course.value=0;MENU.Course.onchange(0)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, p: 0 });
  assert.eq(h.eval("[MENU.Mode.value,MENU.Mode.format(MENU.Mode.value)]"), [0, "8, 9"], "Speeds shows the standard ones");
  // the police test again from 20m; then 15m, which keeps it
  h.tx("MENU.Mode.value=4;MENU.Mode.onchange(4);MENU.Course.value=1;MENU.Course.onchange(1)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 3 });
  // and it's what the menu opens with next time
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Course.format(MENU.Course.value),MENU.Mode.format(MENU.Mode.value)]"), ["15m", "Police 15m"]);
  // with a custom course and speeds from the phone, they're still after it
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",${JSON.stringify(CUSTOM)})`);
  await open(h);
  press(h, 150);
  h.tx("MENU.Mode.value=4;MENU.Mode.onchange(4)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, cm: 18, p: 3, cp: [8.5, 0.25] });
  h.tx("MENU.Course.value=2;MENU.Course.onchange(2)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 18, cm: 18, p: 0, cp: [8.5, 0.25] });
});

test("menu: Mode offers the police test on its printed times next, also on 15m only", async h => {
  await open(h);
  press(h, 150);
  assert.eq(h.eval("MENU.Mode.format(5)"), "Police doc");
  assert(h.eval('g.setFont("12x20").stringWidth("Mode")+g.stringWidth("Police doc")') <= 176 - 12, "fits the menu's row");
  h.tx("MENU.Mode.value=5;MENU.Mode.onchange(5)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, p: 5 });
  h.tx("MENU.Course.value=0;MENU.Course.onchange(0)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, p: 0 });
});

test("the police test: the start screen, countdown, running screen and result say it", async h => {
  // a settings file with it on another course is on 15m
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:3})');
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  let drawn = h.eval("DRAWN");
  for (const s of ["15m", "UK police test"]) assert(drawn.includes(s), `start screen: ${s}: ${drawn}`);
  tap(h);
  drawn = h.eval("DRAWN");
  for (const s of ["Get ready 15m", "UK police test"]) assert(drawn.includes(s), `countdown: ${s}: ${drawn}`);
  await h.wait(3100 + 6900);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().p]`), [15, 3]);
  h.tx("DRAWN=[];drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["1", "2/7", "7.9", "km/h", "15m"]) assert(drawn.includes(s), `running, level 1: ${s}: ${drawn}`);
  h.tx(`${BT}.cancel()`);
  // level 5 (9 shuttles of 5.47 s, 9.9 km/h): 5.4 is the standard for officers
  startAgo(h, 15, timeAt(h, 15, 5, 3, 3) + 1, { p: 3 });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["5", "4/9", "9.9", "510m"]) assert(drawn.includes(s), `running, level 5: ${s}: ${drawn}`);
  h.tx("BARS=[];bar=function(x1,y1,x2,y2,a,b,c){BARS.push([b,c])};drawRun()");
  assert.near(h.eval("BARS")[1][0], (3 + 1 / 5.47) / 9, 0.02, "the level bar: shuttle 4 of 9");
  await h.wait(5000);
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  drawn = h.eval("DRAWN");
  assert(drawn.includes("5.4"), "result: " + drawn);
  assert(drawn.some(s => /level \. shuttle +\(15m\)/.test(s)), "result's course: " + drawn);
  assert(drawn.includes("UK police test"), "result's test: " + drawn);
  // the start screen's last result, and the Results list
  tap(h);
  drawn = h.eval("DRAWN");
  assert(drawn.includes("Last: 5.4 (police)"), "start screen: " + drawn);
  press(h, 150);
  h.tx("MENU.Results()");
  assert(/ police 5\.4$/.test(menuItems(h)[0]), menuItems(h)[0]);
});

// ---------- alternating levels ----------

test("menu: Alternating keeps the speeds and how they alternate, and Mode and Course keep it on", async h => {
  await open(h);
  press(h, 150);
  const file = () => h.eval('require("Storage").readJSON("beeptest.settings.json")');
  assert.eq(h.eval("MENU.Alternating.value"), false);
  h.tx("MENU.Alternating.onchange(true)");
  assert.eq(file().p, "a2x100:0", "2 back and a whole level at first");
  h.tx("MENU.Mode.value=1;MENU.Mode.onchange(1)");
  assert.eq(file().p, "a2x100:1");
  h.tx("MENU.Mode.value=4;MENU.Mode.onchange(4)");
  assert.eq([file().p, file().m], ["a2x100:3", 15]);
  h.tx("MENU.Course.value=0;MENU.Course.onchange(0)");
  assert.eq([file().p, file().m], ["a2x100:0", 20], "the police test is on 15m: the standard speeds");
  assert.eq(h.eval("MENU.Mode.value"), 0);
  h.tx("MENU.Alternating.onchange(false)");
  assert.eq(file().p, 0);
  // as the phone set it last
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:"a4x25:8.5+0.25"})');
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Alternating.value,MENU.Mode.format(MENU.Mode.value)]"), [true, "8.5 +0.25"]);
  h.tx("MENU.Alternating.onchange(false)");
  assert.eq(file().p, [8.5, 0.25]);
  h.tx("MENU.Alternating.onchange(true)");
  assert.eq(file().p, "a4x25:8.5+0.25");
  assert.eq(h.errors, []);
});

test("alternating levels: the start screen, a step back and the next level on the running screen, the result and Results", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:"a2x50:0"})');
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  let drawn = h.eval("DRAWN");
  assert(drawn.includes("8.0, 9.0... 2 back 50%"), "start screen: " + drawn);
  // in level 4, then the step back to level 2 after it
  startAgo(h, 20, 300, { p: '"a2x50:0"' });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["LEVEL", "4", "6/9"]) assert(drawn.includes(s), `level 4: ${s}: ${drawn}`);
  assert(drawn.some(s => /^20m +\d\.\ds +NEXT 2$/.test(s)), "next: " + drawn);
  h.tx(`${BT}.cancel()`);
  startAgo(h, 20, 350, { p: '"a2x50:0"' });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["BACK TO", "2", "4/4", "9.0"]) assert(drawn.includes(s), `step back: ${s}: ${drawn}`);
  assert(drawn.some(s => /NEXT 5$/.test(s)), "next: " + drawn);
  assert(h.eval('g.setFont("6x8").stringWidth("LATE 1/2  8.0s  NEXT 10")') <= 176, "fits");
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  drawn = h.eval("DRAWN");
  for (const s of ["4.9+3", "8.0, 9.0... 2 back 50%"]) assert(drawn.includes(s), `result: ${s}: ${drawn}`);
  tap(h);
  press(h, 150);
  h.tx("MENU.Results()");
  assert(/ 20m alt 4\.9\+3$/.test(menuItems(h)[0]), menuItems(h)[0]);
  for (const p of ['"a20x100:5"', JSON.stringify("a20x100:" + TABLES.T3), '"a20x100:18.25+0.25"'])
    assert(h.eval(`g.setFont("6x8").stringWidth(fmtSpeeds(${p}))`) <= 176, "fits: " + p);
  // on a treadmill the next level's speed is the step back's
  h.tx(`${BT}.start(20,{p:"a2x50:0",tm:7,start:Date.now()-300000})`);
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  assert(drawn.some(s => /^NEXT 9\.0km\/h /.test(s)), "treadmill: " + drawn);
  assert.eq(h.errors, []);
});

// ---------- interval training ----------

test("menu: Intervals is the last Mode, without what goes with speeds, and the others bring it back", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:15,p:"a2x50:3"})');
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Mode.value,MENU.Mode.max,MENU.Mode.format(6)]"), [4, 6, "Intervals"]);
  assert(h.eval('g.setFont("12x20").stringWidth("Mode")+g.stringWidth("Intervals")') <= 176 - 12, "fits the menu's row");
  h.tx("MENU.Mode.onchange(6)");
  await h.wait(100);
  assert.eq(menuItems(h), ["Start test", "Mode", "GPS speed", "Countdown", "Results", "Exit"]);
  assert.eq([h.eval("MENU.Mode.value"), h.eval("MENU[''].selected"), h.eval("settings.p")], [6, 1, "i4x240x180x600"]);
  // other speeds, alternating as they did
  h.tx("MENU.Mode.onchange(1)");
  await h.wait(100);
  assert.eq([h.eval("settings.p"), h.eval("settings.m"), h.eval("MENU.Course.value"), h.eval("MENU.Mode.value")], ["a2x50:1", 15, 1, 1]);
  h.tx("MENU.Mode.onchange(0)");
  await h.wait(100);
  // the phone's own are the ones it turns on
  await h.connect();
  await h.gb({ t: "beeptest-set", p: "i4x480x180" });
  await h.gb({ t: "beeptest-set", p: 0 });
  await h.wait(100);
  h.tx("MENU.Mode.onchange(6)");
  assert.eq(h.eval("settings.p"), "i4x480x180");
  assert.eq(h.errors, []);
});

test("intervals: a warm-up on the start screen, and while it runs", async h => {
  const p = "i4x240x180x600";
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",{m:20,p:"${p}"})`);
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  assert(h.eval("DRAWN").includes("3:00 recovery, 10:00 warm-up"), h.eval("DRAWN").join());
  assert(h.eval('g.setFont("6x8").stringWidth("10:00 recovery, 30:00 warm-up")') <= 176, "fits");
  startAgo(h, 20, 100.5, { p: `"${p}"` });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  const drawn = h.eval("DRAWN");
  for (const s of ["4 x 4:00", "WARM UP"]) assert(drawn.includes(s), s + ": " + drawn);
  assert(drawn.some(s => /^8:(20|19|18)$/.test(s)), "time left: " + drawn);
  assert.eq(h.errors, []);
});

test("intervals: the start screen, countdown, hard part, recovery, an extra one, the result and Results", async h => {
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:"i4x240x180"})');
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  const see = (what, ...all) => {
    const drawn = h.eval("DRAWN");
    for (const s of all) assert(drawn.includes(s), `${what}: ${s}: ${drawn}`);
  };
  see("start", "Intervals", "4 x 4:00", "hard, 3:00 recovery");
  tap(h);
  h.tx("DRAWN=[];drawRun()");
  see("countdown", "Get ready", "4 x 4:00 hard, 3:00 easy");
  h.tx(`${BT}.cancel()`);
  const at = async secs => {
    startAgo(h, 20, secs, { p: '"i4x240x180"' });
    await open(h);
    spyDraw(h);
    h.tx("drawRun()");
  };
  await at(420 + 29.5);
  see("hard", "2 of 4", "HARD");
  assert(h.eval("DRAWN").some(s => /^3:(31|30|29|28)$/.test(s)), "time left: " + h.eval("DRAWN"));
  h.tx(`${BT}.cancel()`);
  await at(420 + 250);
  see("recovery", "2 of 4", "RECOVER");
  h.tx(`${BT}.cancel()`);
  // None after the last one planned: then it's an extra one's.
  const bars = () => h.eval("B1").map(f => Math.round(f * 100) / 100);
  const last = async secs => {
    await at(secs);
    h.tx("B1=[];bar=(function(b){return function(a,c,d,e,f,t,k){B1.push(t);b(a,c,d,e,f,t,k)}})(bar);DRAWN=[];drawRun()");
  };
  await last(3 * 420 + 120);
  see("the last", "4 of 4", "HARD");
  assert(bars().every(f => Math.abs(f - 0.5) < 0.03), "both bars together: " + bars());
  h.tx(`${BT}.cancel()`);
  await last(3 * 420 + 240 + 90);
  see("extra recovery", "Extra 5", "RECOVER");
  assert(Math.abs(bars()[1] - 90 / 420) < 0.03, "the extra one's from its recovery: " + bars());
  h.tx(`${BT}.cancel()`);
  await last(4 * 420 + 120);
  see("extra", "Extra 5", "HARD");
  assert(Math.abs(bars()[1] - 300 / 420) < 0.03, "then its hard part: " + bars());
  h.tx(`${BT}.cancel()`);
  await at(4 * 420 + 250);
  see("extra", "Extra 6", "RECOVER");
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  see("result", "5", "intervals done", "4 x 4:00 hard, 3:00 easy");
  assert(!h.eval("DRAWN").some(s => /\dm\b/.test(s)), "no course or distance: " + h.eval("DRAWN"));
  tap(h);
  press(h, 150);
  h.tx("MENU.Results()");
  assert(/ intervals 5$/.test(menuItems(h)[0]), menuItems(h)[0]);
  assert(h.eval('g.setFont("6x8").stringWidth(fmtSpeeds("i20x360x180"))') <= 176, "fits");
  assert.eq(h.errors, []);
});

// ---------- a custom table (made on the phone) ----------

const TABLE = { m: 18, cm: 18, p: TABLES.T21, cp: TABLES.T21 };

test("menu: Mode offers a custom table the phone set as Table, after the presets, and keeps it as its string", async h => {
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",${JSON.stringify(TABLE)})`);
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Mode.max,MENU.Mode.value,MENU.Mode.format(MENU.Mode.value)]"), [7, 6, "Table"]);
  assert(h.eval('g.setFont("12x20").stringWidth("Mode")+g.stringWidth("Table")') <= 176 - 12, "fits the menu's row");
  // a preset and the police test chosen: the table stays on offer, as it was
  h.tx("MENU.Mode.value=1;MENU.Mode.onchange(1)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 18, cm: 18, p: 1, cp: TABLES.T21 });
  h.tx("MENU.Mode.value=4;MENU.Mode.onchange(4)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 15, cm: 18, p: 3, cp: TABLES.T21 });
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Mode.max,MENU.Mode.format(6)]"), [7, "Table"]);
  // back to it, and any course keeps it (a table runs on any course)
  h.tx("MENU.Mode.value=6;MENU.Mode.onchange(6);MENU.Course.value=2;MENU.Course.onchange(2)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), TABLE);
  h.tx("MENU.Course.value=0;MENU.Course.onchange(0)");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.settings.json")'), { m: 20, cm: 18, p: TABLES.T21, cp: TABLES.T21 });
  // a bad table in the file: none on offer, the standard speeds
  h.tx('require("Storage").writeJSON("beeptest.settings.json",{m:20,p:"t8.50x7",cp:"t8.5x7;"})');
  await open(h);
  press(h, 150);
  assert.eq(h.eval("[MENU.Mode.max,MENU.Mode.value]"), [6, 0]);
});

test("a custom table: the start screen, countdown, running screen, result and Results say it", async h => {
  const T = TABLES.T21;
  h.tx(`require("Storage").writeJSON("beeptest.settings.json",${JSON.stringify(TABLE)})`);
  await open(h);
  spyDraw(h);
  h.tx("showReady()");
  let drawn = h.eval("DRAWN");
  for (const s of ["18m", "Custom table"]) assert(drawn.includes(s), `start screen: ${s}: ${drawn}`);
  tap(h);
  drawn = h.eval("DRAWN");
  for (const s of ["Get ready 18m", "Custom table"]) assert(drawn.includes(s), `countdown: ${s}: ${drawn}`);
  // level 1: 7 shuttles at 8.05 km/h (8.05 s on 18 m)
  await h.wait(3100 + 8050);
  assert.eq(h.eval(`[${BT}.status().m,${BT}.status().p]`), [18, T]);
  h.tx("DRAWN=[];drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["1", "2/7", "8.05", "km/h", "18m"]) assert(drawn.includes(s), `running, level 1: ${s}: ${drawn}`);
  h.tx(`${BT}.cancel()`);
  // level 2, its one shuttle; level 4, 12 shuttles at 9.7 km/h, and its bar
  startAgo(h, 18, timeAt(h, 18, 2, 0, JSON.stringify(T)) + 1, { p: JSON.stringify(T) });
  await open(h);
  spyDraw(h);
  h.tx("drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["2", "1/1", "8.6"]) assert(drawn.includes(s), `running, level 2: ${s}: ${drawn}`);
  h.tx(`${BT}.cancel()`);
  startAgo(h, 18, timeAt(h, 18, 4, 5, JSON.stringify(T)) + 1, { p: JSON.stringify(T) });
  await open(h);
  spyDraw(h);
  h.tx("BARS=[];bar=function(x1,y1,x2,y2,a,b,c){BARS.push([b,c])};drawRun()");
  drawn = h.eval("DRAWN");
  for (const s of ["4", "6/12", "9.7", (7 + 1 + 8 + 5) * 18 + "m"]) assert(drawn.includes(s), `running, level 4: ${s}: ${drawn}`);
  assert.near(h.eval("BARS")[1][0], (5 + 1 / (18 * 3.6 / 9.7)) / 12, 0.02, "the level bar: shuttle 6 of 12");
  press(h, 150);
  h.tx('DRAWN=[];MENU["Stop & save"]()');
  drawn = h.eval("DRAWN");
  assert(drawn.includes("4.5"), "result: " + drawn);
  assert(drawn.some(s => /level \. shuttle +\(18m\)/.test(s)), "result's course: " + drawn);
  assert(drawn.includes("Custom table"), "result's speeds: " + drawn);
  tap(h);
  drawn = h.eval("DRAWN");
  assert(drawn.includes("Last: 4.5 (table)"), "start screen: " + drawn);
  press(h, 150);
  h.tx("MENU.Results()");
  assert(/^\d+\/\d+ table 4\.5$/.test(menuItems(h)[0]), menuItems(h)[0]);
  assert(h.eval(`g.setFont("12x20").stringWidth(${JSON.stringify(menuItems(h)[0])})`) <=
    h.eval('g.setFont("12x20").stringWidth("15/6 police 5.4")'), "no longer than a police test's");
});

test("a custom table's last level: 99 shuttles, its number and the level bar fit, and it ends by itself", async h => {
  const T = TABLES.T21;
  startAgo(h, 18, timeAt(h, 18, 21, 97, JSON.stringify(T)) + 0.5, { p: JSON.stringify(T) });
  await open(h);
  spyDraw(h);
  h.tx("BARS=[];bar=function(x1,y1,x2,y2,a,b,c){BARS.push([b,c])};drawRun()");
  const drawn = h.eval("DRAWN");
  for (const s of ["21", "98/99", "19.05"]) assert(drawn.includes(s), `running, level 21: ${s}: ${drawn}`);
  assert(h.eval('g.setFont("Vector",26).stringWidth("98/99")') <= 176 / 2 - 4, "98/99 fits its half");
  assert.near(h.eval("BARS")[1][0], (97 + 0.5 / (18 * 3.6 / 19.05)) / 99, 0.02, "the level bar");
  await h.wait(2 * 3400 + 500);
  assert(!h.eval(`${BT}.active()`), "it ended after level 21");
  assert.eq(h.eval("view"), "result");
  assert.eq([h.eval('require("Storage").readJSON("beeptest.json")[0].l'), h.eval('require("Storage").readJSON("beeptest.json")[0].s')], [21, 99]);
});

test("countdown: an app change (a long press) keeps it, and the app shows it again", async h => {
  await open(h);
  tap(h);
  await h.wait(500);
  await h.load(); // the clock
  assert(h.eval(`${BT}.status().t`) < 0, "still counting down at the clock");
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "countdown");
  await h.wait(3000);
  assert.eq(h.eval("view"), "run");
});

test("countdown: the screen changes number on the second, locked or not", async h => {
  await open(h);
  tap(h);
  const t0 = h.eval(`${BT}.status().t`);
  await h.wait(400);
  h.tx("Bangle.setLocked(true)"); // redraws a second apart from here, -2.6 or so
  assert(h.eval("Bangle.isLocked()"), "locked");
  spyDraw(h);
  await h.wait(Math.round((-1 - t0) * 1000) - 400 + 30); // just past -1
  assert.eq(h.eval("DRAWN.filter(function(s){return /^\\d$/.test(s)})").pop(), "1");
});

/* A score edited on the phone (beeptest-edit, from 0.0.11): the start
   screen's "Last:", the Results list, the result and its menu say it with
   a *, the result the recorded score under it, and its distance */
test("an edited score: Last:, Results, the result and its menu say it with a *, and the recorded one", async h => {
  startAgo(h, 20, timeAt(h, 20, 8, 1) + 1);
  h.tx(`${BT}.stop(false)`);
  startAgo(h, 15, timeAt(h, 15, 3, 1) + 1);
  h.tx(`${BT}.stop(false)`);
  const f = h.eval('require("Storage").readJSON("beeptest.json")[1].f');
  await open(h);
  spyDraw(h);
  h.tx(`require("beeptest.sync").msg({t:"beeptest-edit",f:${JSON.stringify(f)},l:7,s:3})`);
  // the open start screen shows the newest result, which isn't the edited one
  assert(h.eval("DRAWN").includes("Last: 3.1 (15m)"), "start screen redrawn: " + h.eval("DRAWN"));
  const newest = h.eval('require("Storage").readJSON("beeptest.json")[0].f');
  h.tx(`DRAWN=[];require("beeptest.sync").msg({t:"beeptest-edit",f:${JSON.stringify(newest)},l:2,s:4})`);
  assert(h.eval("DRAWN").includes("Last: 2.4* (15m)"), "start screen: " + h.eval("DRAWN"));
  press(h, 150);
  h.tx("MENU.Results()");
  const items = menuItems(h);
  assert(/ 15m 2\.4\*$/.test(items[0]) && / 20m 7\.3\*$/.test(items[1]), JSON.stringify(items));
  h.tx(`DRAWN=[];MENU[${JSON.stringify(items[1])}]()`);
  const drawn = h.eval("DRAWN");
  assert(drawn.includes("7.3*"), "the edited score: " + drawn);
  assert(drawn.includes("* recorded 8.1  (20m)"), "the recorded one under it: " + drawn);
  assert(drawn.some(s => /^1080m /.test(s)), "7.3's distance, 54 shuttles: " + drawn);
  assert(h.eval('g.setFont("6x8").stringWidth("* recorded 13.12  (100m)")') <= 176, "the line fits");
  tap(h);
  assert.eq(h.eval('MENU[""].title'), "7.3*", "its menu's title");
  // taken off: as recorded again
  h.tx(`require("beeptest.sync").msg({t:"beeptest-edit",f:${JSON.stringify(f)}})`);
  h.tx('DRAWN=[];MENU["Show again"]()');
  const again = h.eval("DRAWN");
  assert(again.includes("8.1") && again.includes("level . shuttle  (20m)"), again);
  assert(again.some(s => /^1240m /.test(s)), again);
  assert.eq(h.errors, []);
});
