/* Turn detection and auto stop (lib.js "turn detection"): the compass
   readings of a runner turning at each end, made up on the watch, and the
   beeps they make or miss.
   Run: node tests/run.js tests/turns.test.js -v */
const { test, assert } = require("./harness");
const { BT, timeAt, spyBuzz, ours } = require("./helpers");

const hist = h => h.eval('require("Storage").readJSON("beeptest.json",1)||[]');

/* A runner on the watch: every 80 ms (the firmware's compass rate) a "mag"
   reading of the earth's field as the runner faces, H across the watch's x
   and y axes, so a turn swings it round (over 0.6 s), plus the arm swing
   (sw, 1.4 Hz) and noise (nz). RUN.lag(t): how far behind the beeps the
   runner turns, s (less than 0: early), as the test's time goes; it must
   grow slower than time does. RUN.stop: when they drop out and stand
   still, facing the way they were. RUN.off: no readings. MISSES: the engine's "miss" events, with
   the lag then. */
const RUNNER = `global.RUN={lag:function(t){return 0.3},stop:1e9,H:20,sw:8,nz:4,seed:1};global.MISSES=[];
Bangle.on("beeptest",function(e){if(e.type=="miss"){var i=${BT}.info();MISSES.push([e.data.k,e.data.x,RUN.lag(i.t)]);}});
global.GEN=setInterval(function(){
var b=${BT},i=b.info();if(!i||i.t<0)return;
var R=RUN,t=Math.min(i.t,R.stop),u=t-R.lag(t),p=b.position(i.m,u,i.p),k=p.total,
f=Math.min(1,(u-p.shuttleStart)/0.6),th=k?(k-1+f)*Math.PI:0,w=2*Math.PI*1.4*i.t,s=i.t>R.stop?0.1:1;
function n(){R.seed=(R.seed*69069+1)%4294967296;return (R.seed/4294967296-0.5)*R.nz;}
if(!R.off)Bangle.emit("mag",{x:30+R.H*Math.cos(th)+R.sw*s*Math.sin(w)+n(),y:-10+R.H*Math.sin(th)+R.sw*s*Math.cos(w)+n(),z:40+R.sw*s*Math.sin(w)+n()});
},80);`.replace(/\n/g, "");

/* Start a test on 20 m that began at level l, shuttle s, with auto stop
   after ms misses in a row (0: off) */
function startAt(h, l, s, ms) {
  h.tx(`${BT}.start(20,{ms:${ms},start:Date.now()-${Math.round(timeAt(h, 20, l, s) * 1000)}})`);
}

// Shuttles done at a score
const total = (h, l, s) => h.eval(`(function(){var n=${BT}.shuttles(20,0),t=${s};for(var i=0;i<${l}-1;i++)t+=n[i];return t})()`);

const missBuzzes = h => h.eval("BUZZ.filter(function(b){return b[1]==100}).length");

test("turns: a runner keeping up, on time or early, is never late; the compass is on only while a test runs", async h => {
  spyBuzz(h);
  h.tx(RUNNER);
  startAt(h, 2, 0, 2);
  assert.eq(h.eval("MAG_USERS"), { beeptest: 1 });
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: false }, "can't tell at first");
  await h.wait(60000);
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: true }, "after a shuttle each way");
  // turning before the beep (arrived early) is just as good
  h.tx("RUN.lag=function(t){return -0.8}");
  await h.wait(60000);
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: true });
  assert.eq(h.eval("MISSES"), []);
  assert.eq(missBuzzes(h), 0);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq(res.late, undefined);
  assert.eq(h.eval("MAG_USERS"), {});
  assert.eq(h.errors, []);
});

test("turns: a runner falling behind gets a warning buzz, then the test stops after 2 late in a row, scored to the last in time", async h => {
  spyBuzz(h);
  h.tx(RUNNER);
  startAt(h, 2, 0, 2);
  await h.wait(40000);
  // slowing down: 0.15 s further behind each second from here
  const x = h.eval(`${BT}.info().t`);
  h.tx(`RUN.lag=function(t){return t<${x}?0.3:0.3+(t-${x})*0.15}`);
  // the phone's Test page hears it at once: late "1", then the end
  await h.connect();
  await h.gb({ t: "beeptest-live", on: true });
  let warned;
  for (let i = 0; i < 60 && h.eval(`${BT}.active()`); i++) {
    await h.wait(1000);
    h.tx('GB({t:"beeptest-live",on:true})');
    if (!warned && h.eval("MISSES.length")) warned = ours(h).filter(e => e.event == "live").pop();
  }
  assert(!h.eval(`${BT}.active()`), "stopped by itself");
  assert.eq([warned.st, warned.miss, warned.late], ["run", "2", "1"]);
  assert(ours(h).some(e => e.event == "live" && e.st == "idle" && e.end == "saved"), "live says it ended, saved");
  const misses = h.eval("MISSES");
  assert.eq(misses.length, 1, "one warning, then the second stops it");
  assert.eq(misses[0][1], 1);
  // late by between 1 and 2 s when it first counted
  assert(misses[0][2] > 1 && misses[0][2] < 2.2, "lag at the first miss " + misses[0][2]);
  assert.eq(missBuzzes(h), 2, "two short buzzes");
  const r = hist(h)[0];
  assert.eq(r.late, 2);
  assert.eq(total(h, r.l, r.s), misses[0][0] - 1, "the score is the beep before the first late one");
  assert.eq(r.d, (misses[0][0] - 1) * 20);
  // the time and the log go on to when it stopped
  assert(r.dur > timeAt(h, 20, r.l, r.s) + 5, `dur ${r.dur}`);
  assert.eq(h.eval("MAG_USERS"), {});
  assert.eq(h.errors, []);
});

test("turns: a runner who drops out and stands still stops the test two beeps on; Auto stop 3 waits for three", async h => {
  for (const ms of [2, 3]) {
    await h.reset();
    spyBuzz(h);
    h.tx(RUNNER);
    startAt(h, 2, 0, ms);
    await h.wait(45000);
    const x = h.eval(`${BT}.info().t`);
    h.tx(`RUN.stop=${x}`);
    const made = h.eval(`${BT}.position(20,${x},0).total`);
    for (let i = 0; i < 60 && h.eval(`${BT}.active()`); i++) await h.wait(1000);
    assert(!h.eval(`${BT}.active()`), "stopped by itself");
    assert.eq(h.eval("MISSES").length, ms - 1);
    const r = hist(h)[0];
    assert.eq([r.late, total(h, r.l, r.s)], [ms, made]);
    // (8 s shuttles: the next beep, ms - 1 more, and 1.5 s to turn)
    assert(r.dur - x > 8 * (ms - 1) && r.dur - x < 8 * ms + 3, `stopped ${r.dur - x} s after`);
  }
});

test("turns: beeps with no compass readings about them aren't late; one who then drops out still stops it", async h => {
  for (const [from, len] of [[0, 12], [3, 12], [6, 18], [2, 9]]) {
    await h.reset();
    spyBuzz(h);
    h.tx(RUNNER);
    startAt(h, 2, 0, 2);
    await h.wait(45000 + from * 1000);
    h.tx("RUN.off=true");
    await h.wait(len * 1000);
    h.tx("RUN.off=false");
    await h.wait(30000);
    assert(h.eval(`${BT}.active()`), `still running after ${len} s without readings`);
    assert.eq(h.eval("MISSES"), []);
  }
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  for (let i = 0; i < 40 && h.eval(`${BT}.active()`); i++) await h.wait(1000);
  assert(!h.eval(`${BT}.active()`), "stopped by itself");
  assert.eq(hist(h)[0].late, 2);
});

test("turns: one late beep, then back on time: a warning, and it counts from 0 again", async h => {
  spyBuzz(h);
  h.tx(RUNNER);
  startAt(h, 2, 0, 2);
  await h.wait(44000);
  // from the middle of a shuttle (8 s), 2 s behind by the next beep, and
  // caught up by the one after
  const x = h.eval(`${BT}.info().t`);
  h.tx(`RUN.lag=function(t){var d=t-${x};return 0.3+(d<0?0:d<4?d/2:d<8?2:d<12?2-(d-8)/2:0)}`);
  await h.wait(60000);
  assert(h.eval(`${BT}.active()`), "still running: " + JSON.stringify([h.eval("MISSES"), x, hist(h)[0]]));
  assert.eq(h.eval("MISSES").length, 1);
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: true });
  assert.eq(missBuzzes(h), 2);
});

test("turns: Warn only: a runner who drops out gets a warning at every beep, counted in a row, and the test goes on", async h => {
  spyBuzz(h);
  h.tx(RUNNER);
  h.tx(`${BT}.start(20,{ms:2,mw:true,start:Date.now()-${Math.round(timeAt(h, 20, 2, 0) * 1000)}})`);
  await h.wait(45000);
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  await h.wait(40000);
  assert(h.eval(`${BT}.active()`), "still running");
  const m = h.eval("MISSES");
  assert(m.length >= 3, "warned at each beep: " + JSON.stringify(m));
  assert.eq(m.map(x => x[1]), m.map((_, i) => i + 1));
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: m.length, ok: true, mw: true });
  assert.eq(missBuzzes(h), 2 * m.length);
  h.tx(`${BT}.cancel()`);
});

test("turns: Count late in the test: two late beeps apart, with beeps made between, stop it at the second", async h => {
  spyBuzz(h);
  h.tx(RUNNER);
  h.tx(`${BT}.start(20,{ms:2,mt:true,start:Date.now()-${Math.round(timeAt(h, 20, 2, 0) * 1000)}})`);
  await h.wait(44000);
  // 2 s behind for one beep, caught up, then the same again 40 s on
  const x = h.eval(`${BT}.info().t`);
  h.tx(`RUN.lag=function(t){var d=(t-${x})%40;return 0.3+(t<${x}?0:d<4?d/2:d<8?2:d<12?2-(d-8)/2:0)}`);
  await h.wait(30000);
  assert(h.eval(`${BT}.active()`), "one late: still running");
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 1, ok: true, mt: true });
  for (let i = 0; i < 40 && h.eval(`${BT}.active()`); i++) await h.wait(1000);
  assert(!h.eval(`${BT}.active()`), "the second late stopped it");
  assert.eq(h.eval("MISSES").length, 1);
  assert.eq(hist(h)[0].late, 2);
});

test("turns: Auto stop off: no compass, no detection, and a runner who stops doesn't end it", async h => {
  h.tx(RUNNER);
  startAt(h, 2, 0, 0);
  assert.eq(h.eval("MAG_USERS"), {});
  await h.wait(30000);
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  await h.wait(40000);
  assert(h.eval(`${BT}.active()`));
  assert.eq(h.eval(`[${BT}.status().turn===undefined,${BT}.info().turn===undefined]`), [true, true]);
});

test("turns: on a treadmill: no compass whatever Auto stop says, no detection, a runner who stops doesn't end it; the result says tm", async h => {
  h.tx(RUNNER);
  h.tx(`${BT}.start(20,{ms:2,tm:true,start:Date.now()-${Math.round(timeAt(h, 20, 2, 0) * 1000)}})`);
  assert.eq(h.eval("MAG_USERS"), {});
  await h.wait(30000);
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  await h.wait(40000);
  assert(h.eval(`${BT}.active()`));
  assert.eq(h.eval(`[${BT}.status().turn===undefined,${BT}.status().tm,${BT}.info().tm]`), [true, 7, 7]);
  assert.eq(h.eval("MISSES"), []);
  const res = h.eval(`${BT}.stop(false)`);
  assert.eq([res.tm, res.late], [7, undefined]);
  assert.eq(hist(h)[0].tm, 7);
});

test("turns: no clear difference between out and back (no signal): it never says late, and never stops a test", async h => {
  h.tx(RUNNER + "RUN.H=0;");
  startAt(h, 2, 0, 2);
  await h.wait(40000);
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  await h.wait(40000);
  assert(h.eval(`${BT}.active()`));
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: false });
  assert.eq(h.eval("MISSES"), []);
});

test("turns: an app change keeps what it learnt, and it carries on telling", async h => {
  h.tx(RUNNER);
  startAt(h, 2, 0, 2);
  await h.wait(40000);
  const tn = h.eval(`${BT}.status().turn`);
  assert.eq(tn.ok, true);
  await h.load(); // the clock: the boot file resumes the test
  assert.eq(h.eval("MAG_USERS"), { beeptest: 1 });
  const st = h.eval('require("Storage").readJSON("beeptest.state.json",1)');
  assert(st.tn && st.tn.na > 4 && st.tn.nb > 4, "learnt readings saved");
  h.tx(RUNNER);
  await h.wait(3000);
  assert.eq(h.eval(`${BT}.status().turn`), { of: 2, x: 0, ok: true }, "telling at once");
  h.tx(`RUN.stop=${h.eval(`${BT}.info().t`)}`);
  for (let i = 0; i < 40 && h.eval(`${BT}.active()`); i++) await h.wait(1000);
  assert(!h.eval(`${BT}.active()`), "stopped by itself");
  assert.eq(hist(h)[0].late, 2);
});

test("turns: misses setting: 0 to 5, anything else is 2", async h => {
  assert.eq(h.eval(`[0,1,5,6,-1,1.5,"2",undefined,null].map(${BT}.misses)`), [0, 1, 5, 2, 2, 2, 2, 2, 2]);
  h.tx(`${BT}.start(20,{ms:9})`);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 2);
  h.tx(`${BT}.cancel()`);
  h.tx(`${BT}.start(20,{ms:-1})`);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.state.json",1).ms'), 0);
});

test("turns: how late is late: turning 1 s after the beep is in time, 1.5 s isn't; a weak signal with a big arm swing and noise is no miss", async h => {
  // [H, arm swing, noise, lag, stops]
  for (const [H, sw, nz, lag, stops] of [[20, 20, 10, 1, false], [20, 20, 10, 1.5, true], [10, 20, 10, 0.3, false]]) {
    await h.reset();
    h.tx(RUNNER + `RUN.H=${H};RUN.sw=${sw};RUN.nz=${nz};RUN.lag=function(){return ${lag}};`);
    startAt(h, 2, 0, 2);
    await h.wait(stops ? 60000 : 240000);
    assert.eq([h.eval(`${BT}.active()`), h.eval("MISSES").length > 0], [!stops, stops], `H ${H}, swing ${sw}, noise ${nz}, ${lag} s late`);
  }
});
