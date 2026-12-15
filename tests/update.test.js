/* The phone app's update of Beep Test (tools/install.js installJson, which
   `npm run watch-app` writes to android/src/watch-app.json for the phone
   app to carry): it installs on an empty watch, over 0.03 (0.0.3) as released and
   over the current version, keeps every data file byte for byte, gets
   there when lines are lost or corrupted, never leaves the watch
   half-installed, and refuses while a test runs or when Storage is too
   full. The phone's side is android/src/watch_app.rs.

   tests/fixtures/update-watch.txt is what the watch prints for the scripted
   loss below (the phone app's tests feed it to its updater and check it
   sends exactly the lines that were lost); `BEEP_BLESS=1 node tests/run.js
   tests/update.test.js` writes it again.

   Run: node tests/run.js tests/update.test.js */
const fs = require("fs");
const os = require("os");
const path = require("path");
const { execFileSync } = require("child_process");
const { test, assert } = require("./harness");
const { PACKAGE, ours, makeLog, readFile, startAgo } = require("./helpers");
const installer = require("../tools/install");
const { BANGLE_DIR } = require("./emulator");

const ROOT = path.join(__dirname, "..");
const meta = JSON.parse(fs.readFileSync(path.join(ROOT, "metadata.json")));
const UPDATE_WATCH = path.join(__dirname, "fixtures", "update-watch.txt");
/* Beep Test 0.03 (0.0.3 now), as released (main before the phone app): no sync module,
   no GB() in its boot file. git needs the history (actions/checkout with
   fetch-depth 0 in .github/workflows/test.yml). */
const V003 = "ab5e5808b17e7be0678d07dcb90625b89ff0f655";
/* The scripted loss of update-watch.txt: these lines of the code lost on
   the way (3 and 10), or with a byte changed (20, which fails its CRC). */
const LOST = [3, 10], CORRUPT = 20;

/* What a file holds once the update has installed it: the source
   compacted, the icon as the App Loader evaluates it. */
const phoneContent = f => f.evaluate ? installer.installedContent(f) : installer.compact(f.content);
/* The `updated` answers the watch sent (their extras) */
const answers = h => ours(h).filter(e => e.event == "updated");
const lineAt = (code, n) => code.split("\n")[n] + "\n";
const read = (h, name) => h.eval(`(function(s){return s===undefined?"(none)":s})(require("Storage").read(${JSON.stringify(name)}))`);
const spare = h => h.eval('require("Storage").list(/^beeptest\\.upd/)');
/* What Gadgetbridge would try to parse as JSON: console lines starting
   with "{" (the harness's own h.eval answers are between \x01 and \x02,
   and the emulator keeps only the tail of a long console line, so one may
   be there from wherever it was cut to its \x02; the watch's messages to
   the phone go to SENT, not the console) */
const jsonish = h => h.log.join("\n").replace(/\x01[^]*?\x02/g, "").replace(/[^\n]*\x02/g, "")
  .split("\n").filter(l => l.startsWith("{"));

/* The set-up code inside line 0 (installJson's checked()), and the CRC32
   the line carries for it. */
function setupOf(line0) {
  const m = /^\x10\(function\(b,c\)\{[^"]*\}\)\("([A-Za-z0-9+/=]+)",(\d+)\)$/.exec(line0);
  assert(m, "line 0 is the checked set-up: " + JSON.stringify(line0.slice(0, 80)));
  return { code: Buffer.from(m[1], "base64").toString("latin1"), crc: +m[2] };
}

/* The phone sends the update as Gadgetbridge does: every line in one go. */
function send(h, code) {
  h.emu.tx(code);
}

/* The files of an app as installed by the App Loader, from metadata.json
   at `root` (the installer's own installCode), after taking away every
   Beep Test file but the data; then a load(), which rebuilds the boot code
   as after a restart. */
const APP_FILES = meta.storage.map(s => s.name).concat(["beeptest.info"]);
async function installFrom(h, root) {
  h.tx(`${JSON.stringify(APP_FILES)}.forEach(function(f){require("Storage").erase(f)})`);
  if (root) for (const l of installer.installCode(root).split("\n")) if (l) h.tx(l);
  await h.load();
}

/* metadata.json and the storage files of Beep Test at commit `commit`, in a
   new directory. */
function checkout(commit) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "beeptest-"));
  const show = f => {
    try {
      return execFileSync("git", ["show", `${commit}:${f}`], { cwd: ROOT, stdio: ["ignore", "pipe", "pipe"] });
    } catch (e) {
      throw new Error(`git show ${commit.slice(0, 7)}:${f} failed (a shallow clone? fetch the history: ` +
        `git fetch --unshallow, or fetch-depth: 0 in CI): ${String(e.stderr || e.message).trim()}`);
    }
  };
  fs.writeFileSync(path.join(dir, "metadata.json"), show("metadata.json"));
  for (const s of JSON.parse(fs.readFileSync(path.join(dir, "metadata.json"))).storage)
    fs.writeFileSync(path.join(dir, s.url), show(s.url));
  return dir;
}

/* Results, settings, the sync's record of deletes and two logs (StorageFiles),
   as a watch that has been used has them. Returns every data file's name. */
function useTheWatch(h) {
  const hist = [makeLog(h, 1781344800, 20, 400), makeLog(h, 1781258400, 15, 150)];
  h.tx(`require("Storage").writeJSON("beeptest.json",${JSON.stringify(hist)});` +
    `require("Storage").writeJSON("beeptest.settings.json",{m:15,gps:true});` +
    `require("Storage").writeJSON("beeptest.sync.json",{del:["beeptest.1781085600.csv"]})`);
  return ["beeptest.json", "beeptest.settings.json", "beeptest.sync.json", "beeptest.1781344800.csv", "beeptest.1781258400.csv"];
}
const contents = (h, names) => names.map(f => readFile(h, f));

/* After an install: every file is the update's, beeptest.info is the App
   Loader's, the spare file is gone. */
function installed(h, version) {
  const files = installer.appFiles();
  for (const f of files) assert.eq(read(h, f.name), phoneContent(f), f.name);
  const m = Object.assign({}, meta, { version });
  assert.eq(read(h, "beeptest.info"), installer.appInfo(m, files.map(f => f.name)), "beeptest.info as the App Loader writes it");
  assert.eq(spare(h), [], "spare file gone");
}

/* The update's own reload (500 ms after it says so), then the boot code:
   the watch says state by itself, and answers a sync with the new
   version. */
async function bootsAndSyncs(h, version) {
  await h.wait(1500);
  await h.wait(1000);
  const states = ours(h).filter(e => e.event == "state");
  assert(states.length >= 1 && states[states.length - 1].v == version, "the new boot file says state after the reload: " + JSON.stringify(states));
  const from = ours(h).length;
  await h.gb({ t: "beeptest-sync", n: "7" });
  const answer = ours(h).slice(from);
  assert.eq(answer.map(e => [e.event, e.v, e.n]), [["state", version, "7"]], "the sync is answered");
}

test("android/src/watch-app.json is up to date", async () => {
  const want = installer.watchAppFile();
  const have = fs.existsSync(installer.WATCH_APP) ? fs.readFileSync(installer.WATCH_APP, "utf8") : "";
  assert(have == want, "android/src/watch-app.json (the update the phone app carries) isn't what the watch files " +
    "make now: run `npm run watch-app` and commit it");
});

test("the update's lines: ASCII, echo off, short pieces a lost byte can't leave open", async () => {
  const json = installer.installJson();
  assert.eq([json.id, json.version], [meta.id, meta.version]);
  assert(!/[^\x00-\x7f]/.test(json.code), "ASCII only: Gadgetbridge sends ISO-8859-1");
  const lines = json.code.split("\n");
  assert.eq(lines.pop(), "", "ends with a newline");
  assert(lines.every(l => l.startsWith("\x10")), "echo off");
  assert(lines.slice(1).every(l => /^\x10BU\.(p="\d+ [0-9a-z]+ [A-Za-z0-9+/=]+"|e=1)$/.test(l) && l.length < 600), "short, bracket-free lines");
  assert.eq(lines[lines.length - 1], "\x10BU.e=1");
  lines.slice(1, -1).forEach((l, i) => assert(l.startsWith(`\x10BU.p="${i} `), "piece " + i + " is line " + (i + 1)));
  assert(lines[0].length < 4500, "set-up line: " + lines[0].length);
  // line 0 carries its own CRC, and runs nothing until it has checked it
  const setup = setupOf(lines[0]);
  assert.eq(setup.crc, installer.crc32(setup.code), "line 0's CRC is its code's");
  assert(setup.code.startsWith("(function(){var S=require(\"Storage\")"), "the set-up code: " + setup.code.slice(0, 40));
  // compacted, then base64 (4/3): about the size of the sources
  assert(json.code.length < 1.1 * installer.appFiles().reduce((n, f) => n + f.content.length, 0), "about the files' size: " + json.code.length);
  // the data files are never written: only the app's files, the info and
  // the marker that has the new boot file say state
  const plan = JSON.parse(/F=(\[\[.*?\]\]),N=/.exec(setup.code)[1]);
  assert.eq(plan.map(f => f[0]), APP_FILES);
  for (const d of meta.data) {
    const name = d.name || d.wildcard;
    assert(!setup.code.includes(JSON.stringify(name)) || name == "beeptest.state.json" || name == "beeptest.xfer" || name == "beeptest.upd", name + " untouched");
  }
});

test("metadata.json lists the spare file as data, where no log or wildcard matches it", async () => {
  assert(meta.data.some(d => d.name == "beeptest.upd"), "an uninstall removes beeptest.upd");
  const wild = meta.data.filter(d => d.wildcard).map(d => new RegExp("^" + d.wildcard.replace(/\./g, "\\.").replace(/\*/g, ".*") + "$"));
  assert(!wild.some(r => r.test("beeptest.upd")), "no wildcard matches it");
  assert(!/^beeptest\.\d+\.csv$/.test("beeptest.upd"), "not a log's name");
});

test("beeptest.info is what the App Loader writes (BangleApps' createAppJSON)", async () => {
  global.Const = global.Const || { SINGLE_APP_ONLY: false, FILES_IN_FS: false };
  const log = console.log;
  console.log = () => {}; // espruinotools says what it loads
  let AppInfo;
  try { AppInfo = require(path.join(BANGLE_DIR, "BangleApps/core/js/appinfo.js")); } finally { console.log = log; }
  const files = meta.storage.map(s => ({ name: s.name, content: "x" }));
  const out = await AppInfo.createAppJSON(meta, files);
  const info = out.find(f => f.name == "beeptest.info");
  assert.eq(installer.appInfo(meta, meta.storage.map(s => s.name)), info.content);
  assert(info.content.includes(";beeptest.*.csv"), "the logs as StorageFiles: " + info.content);
});

test("installs on a watch with no Beep Test", async h => {
  await installFrom(h, null);
  assert.eq(h.eval('require("Storage").list(/^beeptest/)'), [], "nothing of Beep Test");
  await h.connect();
  h.log.length = 0;
  send(h, installer.installJson(ROOT, "9.99.1").code);
  assert.eq(answers(h), [{ event: "updated", ok: "true", resend: "", why: "", version: "9.99.1" }]);
  installed(h, "9.99.1");
  await bootsAndSyncs(h, "9.99.1");
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "ready", "the compacted app runs");
  assert.eq(jsonish(h), []);
});

test("installs over 0.03 as released, keeping results, settings and logs byte for byte", async h => {
  await installFrom(h, checkout(V003));
  assert.eq(h.eval('require("Storage").readJSON("beeptest.info",1).version'), "0.03");
  assert.eq(read(h, "beeptest.sync"), "(none)", "0.03 has no sync module");
  const data = useTheWatch(h);
  const before = contents(h, data);
  await h.load("beeptest.app.js");
  await h.connect();
  // 0.03 doesn't answer a sync (GB() goes to Android Integration)
  await h.gb({ t: "beeptest-sync" });
  assert.eq(ours(h), [], "0.03 says nothing");
  h.log.length = 0;
  send(h, installer.installJson().code);
  assert.eq(answers(h), [{ event: "updated", ok: "true", resend: "", why: "", version: meta.version }]);
  installed(h, meta.version);
  assert.eq(contents(h, data), before, "data files unchanged");
  await bootsAndSyncs(h, meta.version);
  assert.eq(contents(h, data), before, "data files unchanged after the reload");
  // the history reaches the phone as it was
  const state = ours(h).filter(e => e.event == "state").pop();
  assert.eq(state.hist, h.eval('(function(){var s=JSON.stringify(require("Storage").readJSON("beeptest.json",1));return s.length+":"+(E.CRC32(s)>>>0)})()'));
  assert(!state.hist.startsWith("0:"), "a history");
  assert.eq([state.m, state.gps], ["15", "true"], "the settings");
  // the app and its widget, with the boot code rebuilt
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "ready");
  startAgo(h, 20, 30);
  await h.load();
  await h.wait(1500);
  assert.eq(h.eval("WIDGETS.beeptest.width"), 30, "the widget shows the running test");
  assert.eq(jsonish(h), []);
});

test("installs over the current version from inside the app, keeping the data", async h => {
  const data = useTheWatch(h);
  const before = contents(h, data);
  await h.load("beeptest.app.js");
  await h.connect();
  h.log.length = 0;
  send(h, installer.installJson(ROOT, "9.99.2").code);
  assert.eq(answers(h).map(a => a.ok), ["true"]);
  installed(h, "9.99.2");
  assert.eq(contents(h, data), before, "data files unchanged");
  await bootsAndSyncs(h, "9.99.2");
  assert.eq(jsonish(h), []);
});

test("lost and corrupted lines are asked for again, and sending them completes it (tests/fixtures/update-watch.txt)", async h => {
  const data = useTheWatch(h);
  const before = contents(h, data);
  await h.load("beeptest.app.js");
  await h.connect();
  const code = installer.installJson().code, lines = code.split("\n");
  const sent = lines.slice();
  sent[CORRUPT] = sent[CORRUPT].slice(0, 40) + (sent[CORRUPT][40] == "A" ? "B" : "A") + sent[CORRUPT].slice(41);
  for (const n of LOST.slice().reverse()) sent.splice(n, 1);
  h.log.length = 0;
  send(h, sent.join("\n"));
  const want = [...LOST, CORRUPT].sort((a, b) => a - b).join(",");
  assert.eq(answers(h), [{ event: "updated", ok: "false", resend: want, why: "", version: meta.version }]);
  assert.eq(h.eval('require("Storage").readJSON("beeptest.info",1).version'), meta.version, "nothing installed yet");
  assert.eq(read(h, "beeptest.app.js"), installer.appFiles()[0].content, "the app as it was");
  // the phone sends those lines and the end again
  send(h, want.split(",").map(n => lineAt(code, +n)).join("") + lineAt(code, lines.length - 2));
  assert.eq(answers(h).map(a => a.ok), ["false", "true"]);
  installed(h, meta.version);
  assert.eq(contents(h, data), before, "data files unchanged");
  assert.eq(jsonish(h), []);

  const printed = h.lines().filter(l => { const m = JSON.parse(l); return m.package == PACKAGE && m.extra.event == "updated"; });
  assert(printed.every(l => /^[\x20-\x7e]*$/.test(l)), "ASCII, one message a line");
  const text = printed.join("\n") + "\n";
  if (process.env.BEEP_BLESS) {
    fs.writeFileSync(UPDATE_WATCH, text);
    console.log(`       wrote ${path.relative(process.cwd(), UPDATE_WATCH)} (${printed.length} lines)`);
  } else {
    const have = fs.existsSync(UPDATE_WATCH) ? fs.readFileSync(UPDATE_WATCH, "latin1") : "";
    assert(have == text, "tests/fixtures/update-watch.txt is out of date (now " + JSON.stringify(text) + "). If the change is " +
      "meant, run BEEP_BLESS=1 node tests/run.js tests/update.test.js, then the phone app's tests (cd android && cargo test --test fixtures)");
  }
  h.errors.length = 0; // the corrupted line's error is expected
});

test("a lost first line: the watch says nothing, and Ctrl-C then all of it again installs", async h => {
  await h.load("beeptest.app.js");
  await h.connect();
  const code = installer.installJson(ROOT, "9.99.3").code;
  const first = code.indexOf("\n") + 1;
  send(h, code.slice(first));
  await h.wait(1000);
  assert.eq(answers(h), [], "no answer");
  assert.eq(read(h, "beeptest.info").includes('"version":"' + meta.version + '"'), true, "nothing installed");
  assert.eq(spare(h), []);
  // a packet lost from the middle of the first line: it fails its CRC
  send(h, code.slice(0, 700) + code.slice(828));
  await h.wait(1000);
  assert.eq(answers(h), [], "still no answer");
  assert.eq(h.eval("global.BU===undefined"), true, "nothing set up");
  // one lost from its end: the console is left inside a string and a
  // bracket, and swallows the rest
  send(h, code.slice(0, first - 100) + code.slice(first - 1));
  await h.wait(1000);
  assert.eq(answers(h), [], "still no answer");
  // what the phone does then
  send(h, " \x03");
  await h.wait(1000);
  send(h, code);
  assert.eq(answers(h).map(a => [a.ok, a.version]), [["true", "9.99.3"]]);
  installed(h, "9.99.3");
  h.errors.length = 0; // the cut lines' errors are expected
  assert.eq(jsonish(h), []);
});

/* A byte lost from line 0 (the set-up). Nothing else checks it, and a
   line that is still JavaScript would run another installer (a file name
   in its plan one letter short, the copy loop's f[2] as [2]...): so it
   checks its own CRC. Every position of the wrapper around the code, every
   byte of the plan's names and of the code that copies the files, and
   every 40th byte else: the whole update goes with that line 0, and the
   watch either installs all of it and says so, or (nearly always) does
   nothing and says nothing, which the phone answers with Ctrl-C and all
   of it again. Never anything in between, and no stray files. */
test("a byte lost anywhere in line 0 installs all of it or nothing, never part", async h => {
  await h.connect();
  const code = installer.installJson(ROOT, "9.99.9").code, lines = code.split("\n");
  const line0 = lines[0], rest = code.slice(line0.length);
  const setup = setupOf(line0).code;
  const start = line0.indexOf('("') + 2, end = line0.lastIndexOf('"');
  // the base64 characters that hold setup bytes [from, to)
  const b64 = (from, to) => { const out = []; for (let i = 4 * Math.floor(from / 3); i < 4 * Math.ceil(to / 3); i++) out.push(start + i); return out; };
  const at = [];
  for (let i = 0; i < start + 4; i++) at.push(i);
  for (let i = end - 4; i < line0.length; i++) at.push(i);
  for (const name of APP_FILES) { const i = setup.indexOf(JSON.stringify(name)); at.push(...b64(i, i + name.length + 2)); }
  const loop = setup.indexOf("F.forEach(function(f){S.write(f[0]");
  assert(loop > 0, "the copy loop");
  at.push(...b64(loop, loop + 60));
  for (let i = start; i < end; i += 40) at.push(i);
  const positions = [...new Set(at)].sort((a, b) => a - b);
  const names = APP_FILES;
  const sig = () => h.eval(`${JSON.stringify(names)}.map(function(f){var s=require("Storage").read(f);return s===undefined?-1:E.CRC32(s)>>>0})` +
    `.concat([require("Storage").list(/^beep/).sort().join(",")])`);
  const old = sig();
  let installs = 0;
  for (const j of positions) {
    const from = answers(h).length;
    send(h, line0.slice(0, j) + line0.slice(j + 1) + rest);
    // (before the install's reload; with Ctrl-C first if the console is
    // left waiting for the rest of a string or bracket)
    const said = (await heard(h)).slice(from);
    await h.wait(1500);
    // what the phone does when the watch says nothing
    send(h, " \x03");
    await h.wait(200);
    h.errors.length = 0;
    const now = sig();
    const where = `byte ${j} (${JSON.stringify(line0.slice(Math.max(0, j - 8), j))}-${JSON.stringify(line0[j])})`;
    if (said.length) {
      assert.eq(said.map(a => [a.ok, a.version]), [["true", "9.99.9"]], where + ": installed and said so");
      installed(h, "9.99.9");
      installs++;
      await h.reset(); await h.connect();
      assert.eq(sig(), old);
    } else {
      assert.eq(now, old, where + ": nothing changed, no stray files");
      assert.eq(h.eval("global.BU===undefined"), true, where + ": nothing set up");
    }
  }
  assert(positions.length > 200, "positions: " + positions.length);
  console.log(`       ${positions.length} positions: ${installs} installed it whole, the rest did nothing`);
});

test("every piece lost: all of them are asked for, and sending them installs", async h => {
  await h.connect();
  const code = installer.installJson(ROOT, "9.99.4").code, lines = code.split("\n");
  send(h, lines[0] + "\n" + lines[lines.length - 2] + "\n");
  const all = lines.slice(1, -2).map((l, i) => i + 1);
  assert.eq(answers(h), [{ event: "updated", ok: "false", resend: all.join(","), why: "", version: "9.99.4" }]);
  send(h, all.map(n => lineAt(code, n)).join("") + lineAt(code, lines.length - 2));
  assert.eq(answers(h).map(a => a.ok), ["false", "true"]);
  installed(h, "9.99.4");
});

test("an update nobody finishes leaves Beep Test as it was", async h => {
  const files = installer.appFiles();
  const was = () => files.map(f => read(h, f.name)).concat([read(h, "beeptest.info")]);
  const before = was();
  const data = useTheWatch(h);
  const kept = contents(h, data);
  await h.load("beeptest.app.js");
  await h.connect();
  // a piece is missing at the end, and the phone doesn't send it again
  const lines = installer.installJson(ROOT, "9.99.5").code.split("\n");
  send(h, lines.filter((l, n) => n != 4).join("\n"));
  assert.eq(answers(h), [{ event: "updated", ok: "false", resend: "4", why: "", version: "9.99.5" }]);
  assert(spare(h).length == 1, "the spare file waits for it");
  await h.wait(installer.RESEND_WAIT + 1000);
  assert.eq(was(), before, "files unchanged");
  assert.eq(spare(h), [], "spare file gone");
  assert.eq(contents(h, data), kept, "data unchanged");
  // the lines stop half way (the phone app closed), with no end
  send(h, lines.slice(0, 20).join("\n") + "\n");
  assert(spare(h).length == 1);
  await h.wait(installer.RESEND_WAIT + 1000);
  assert.eq(was(), before, "files unchanged");
  assert.eq(spare(h), [], "spare file gone");
  // and a reload in the middle of one (the user opened an app): the boot
  // file deletes the spare file
  send(h, lines.slice(0, 20).join("\n") + "\n");
  await h.load("beeptest.app.js");
  assert.eq(spare(h), [], "spare file gone after a reload");
  assert.eq(h.eval("view"), "ready", "Beep Test still runs");
  assert.eq(h.eval('require("Storage").readJSON("beeptest.info",1).version'), meta.version);
  assert.eq(contents(h, data), kept, "data unchanged");
});

test("never while a test is running: the watch says so and the test goes on", async h => {
  const data = useTheWatch(h);
  await h.load("beeptest.app.js");
  startAgo(h, 20, 60);
  await h.wait(1000);
  await h.connect();
  const files = installer.appFiles().map(f => read(h, f.name));
  const kept = contents(h, data.filter(f => f != "beeptest.json"));
  h.log.length = 0;
  send(h, installer.installJson(ROOT, "9.99.6").code);
  await h.wait(500);
  assert.eq(answers(h), [{ event: "updated", ok: "false", resend: "", why: "test", version: "9.99.6" }]);
  assert.eq(installer.appFiles().map(f => read(h, f.name)), files, "nothing installed");
  assert.eq(spare(h), [], "no spare file");
  assert.eq(h.eval("global.BU===undefined"), true, "the end line cleared up");
  assert.eq(h.eval('require("beeptest").active()'), true, "the test goes on");
  assert.eq(contents(h, data.filter(f => f != "beeptest.json")), kept);
  assert.eq(h.errors, [], "the refused lines print nothing");
  assert.eq(jsonish(h), []);
  // the same with only the state file (the engine not loaded yet, as after
  // a restart before the boot file ran)
  h.tx('require("beeptest").cancel()');
  h.tx('require("Storage").writeJSON("beeptest.state.json",{start:getTime(),m:20,file:"beeptest.9.csv"})');
  await h.load(); // the boot file resumes it
  h.tx("global.SENT=[]");
  send(h, installer.installJson(ROOT, "9.99.6").code);
  assert.eq(answers(h).pop().why, "test");
  h.errors.length = 0;
});

test("Storage too full for the spare file: the watch says so and keeps what it had", async h => {
  const files = installer.appFiles();
  const before = files.map(f => read(h, f.name));
  await h.connect();
  // leave 20 kB, less than the spare file and the copies need
  const s = h.eval('require("Storage").getStats()');
  h.tx(`require("Storage").write("fill.bin","x",0,${s.freeBytes + s.trashBytes - 20000})`);
  assert(h.eval('(function(s){return s.freeBytes+s.trashBytes})(require("Storage").getStats())') < 25000, "storage full");
  h.log.length = 0;
  send(h, installer.installJson(ROOT, "9.99.7").code);
  assert.eq(answers(h), [{ event: "updated", ok: "false", resend: "", why: "storage", version: "9.99.7" }]);
  assert.eq(files.map(f => read(h, f.name)), before, "nothing installed");
  assert.eq(spare(h), []);
  assert.eq(h.eval("global.BU===undefined"), true);
  assert.eq(h.errors, []);
  assert.eq(jsonish(h), []);
  h.tx('require("Storage").erase("fill.bin")');
  await h.load("beeptest.app.js");
  assert.eq(h.eval("view"), "ready");
});

/* Bluetooth dropping packets, with the phone doing what watch_app.rs does:
   send again the lines the watch asks for, or, if it says nothing, Ctrl-C
   and all of it, up to MAX_TRIES sends (watch_app.rs MAX_TRIES). Each of 5 updates loses 2% of its 128-byte packets,
   every time it's sent; all of them get there, and the console stays quiet
   for Gadgetbridge. (blink's test.) */
const MAX_TRIES = 8;
/* answers(h), when a lost newline left the console waiting for more (the
   test's own question to the watch would be swallowed): then the watch
   has said nothing, and the phone's Ctrl-C clears it. */
async function heard(h) {
  try { return answers(h); } catch (e) { send(h, " \x03"); await h.wait(1000); h.errors.length = 0; return answers(h); }
}
test("updates get there over a link that drops packets", async h => {
  let seed = 9; // (8 until the treadmill options made the update longer; 7 until 0.0.15 made the update 5 KB longer: which packets a seed loses moves with the length, and a few seeds, on main too, lose the 4 KB first line too often for 8 tries)
  const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
  const lose = text => { let out = ""; for (let i = 0; i < text.length; i += 128) if (rnd() >= 0.02) out += text.slice(i, i + 128); return out; };
  const code = installer.installJson(ROOT, "9.99.8").code, lines = code.split("\n"), end = lines[lines.length - 2] + "\n";
  const tries = [];
  for (let k = 0; k < 5; k++) {
    await h.reset(); await h.load("beeptest.app.js"); await h.connect();
    let text = code, n = 0, ok = false;
    while (!ok && n < MAX_TRIES) {
      n++;
      const from = answers(h).length;
      send(h, lose(text));
      h.errors.length = 0;
      const a = (await heard(h)).slice(from);
      if (a.length && a[0].ok == "true") ok = true;
      else if (a.length && a[0].resend) text = a[0].resend.split(",").map(i => lines[+i] + "\n").join("") + end;
      else { send(h, " \x03"); await h.wait(1000); text = code; }
    }
    assert(ok, `update ${k} got there (tries: ${n})`);
    tries.push(n);
    assert.eq(jsonish(h), [], "nothing for Gadgetbridge to read as JSON");
    await h.wait(1500);
    assert.eq(h.eval('require("Storage").readJSON("beeptest.info",1).version'), "9.99.8");
    assert.eq(spare(h), []);
  }
  console.log("       tries per update: " + tries.join(" "));
});
