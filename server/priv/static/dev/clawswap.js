// clawswap's dev chrome (https://cbishopvelti.github.io/clawswap/page.html), loaded only in dev:
// a footer bar with the current branch, a Branches button that opens clawswap's page for this
// project above it (a press outside it or Escape closes it), a Pull button, and a reload once a switch or pull is done (it restarts the
// server, which doesn't reload this page).
// It shows nothing while clawswap isn't running this project.
(() => {
  const script = document.currentScript;
  let CLAWSWAP = script.dataset.clawswap; // e.g. http://localhost:27390/p/beep
  if (!CLAWSWAP || navigator.webdriver) return; // and no chrome in Chrome a walkthrough drives
  // A page opened at this computer's network address (http://192.168.2.227:4017) may not fetch
  // localhost (Chrome's Local Network Access), so it asks clawswap at that same address. clawswap
  // answers there browsers on this computer, and other devices once they've signed in: until then
  // the bar offers Sign in, which opens clawswap's sign-in form (it asks for the code that "Sign in a
  // device" on clawswap's front page shows on the computer). Not from an https page: that would be
  // mixed content, while localhost isn't.
  const daemon = new URL(CLAWSWAP, location.href);
  const loopback = ["localhost", "127.0.0.1", "[::1]"];
  if (
    location.protocol === "http:" &&
    loopback.includes(daemon.hostname) &&
    !loopback.includes(location.hostname)
  ) {
    daemon.hostname = location.hostname;
    CLAWSWAP = daemon.href.replace(/\/$/, "");
  }
  // Hologram may run this again when it navigates; one bar and one event stream are enough.
  if (window.__clawswapBar) return;

  // A footer bar across the bottom of the page: the branch on the left, Branches and Pull on the
  // right, and clawswap's page opening above it.
  const bar = document.createElement("footer");
  bar.id = "clawswap-bar";
  bar.hidden = true;
  bar.style.cssText =
    "position:fixed;left:0;right:0;bottom:0;z-index:9999;font:13px system-ui,sans-serif;background:var(--color-base-200,Canvas);color:var(--color-base-content,CanvasText);border-top:1px solid #8884";
  bar.innerHTML = `
    <style id="clawswap-room"></style>
    <iframe id="clawswap-frame" title="clawswap" allow="hid" hidden
      style="position:absolute;right:12px;bottom:calc(100% + 6px);width:420px;max-width:calc(100vw - 24px);height:480px;max-height:70vh;border:1px solid #8884;border-radius:8px;background:Canvas;box-shadow:0 4px 20px #0003"></iframe>
    <div style="display:flex;gap:6px;align-items:center;padding:6px 12px">
      <span style="opacity:.7">clawswap</span>
      <code id="clawswap-branch" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></code>
      <span style="flex:1"></span>
      <button id="clawswap-branches" type="button" class="btn btn-xs">Branches</button>
      <button id="clawswap-pull" type="button" class="btn btn-xs">↓ Pull</button>
    </div>`;

  window.__clawswapBar = bar;

  // Hologram renders the whole document, body included, so it drops a bar appended to the body
  // and the body's padding on every render and navigation. Put both back whenever that happens.
  // The padding keeps the bar off the end of the page. A pop-up (daisyUI's .modal) is fixed over
  // the whole window, where padding does nothing, so the bar lay over its bottom edge: the map
  // pop-ups' Cancel and Save. Pop-ups end where the bar starts instead, by a rule kept in the bar.
  const room = bar.querySelector("#clawswap-room");
  const keep = () => {
    if (!document.body) return;
    if (!bar.isConnected) document.body.appendChild(bar);
    const pad = bar.hidden ? "" : `${bar.offsetHeight}px`;
    if (document.body.style.paddingBottom !== pad) document.body.style.paddingBottom = pad;
    const rule = pad && `.modal { height: calc(100% - ${pad}); }`;
    if (room.textContent !== rule) room.textContent = rule;
  };

  const start = () => {
    keep();
    new MutationObserver(keep).observe(document.documentElement, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["style", "hidden"],
    });
    const frame = bar.querySelector("#clawswap-frame");
    const pull = bar.querySelector("#clawswap-pull");
    const branch = bar.querySelector("#clawswap-branch");

    // Load the frame with the page and only hide it, so it follows a switch with the menu closed.
    frame.src = CLAWSWAP;
    bar.querySelector("#clawswap-branches").onclick = () => (frame.hidden = !frame.hidden);
    // The menu closes on a press anywhere outside the bar and on Escape. On window, in the capture
    // phase, so a page that stops a click or key on its way (Hologram's handlers) can't keep it open.
    // A press in the frame never reaches this page, so it doesn't close it; nor does a key pressed
    // once you've clicked in the frame, so clawswap's page posts { clawswap: "escape" } for that
    // (https://cbishopvelti.github.io/clawswap/page.html#escape).
    const close = () => (frame.hidden = true);
    addEventListener("pointerdown", (e) => !frame.hidden && !bar.contains(e.target) && close(), true);
    addEventListener("keydown", (e) => e.key === "Escape" && close(), true);
    const origin = new URL(CLAWSWAP, location.href).origin;
    addEventListener("message", (e) => e.origin === origin && e.data?.clawswap === "escape" && close());

    // Signed in on clawswap's form in the frame: start again, now that clawswap answers this device.
    addEventListener("message", (e) => e.origin === origin && e.data?.clawswap === "signed-in" && location.reload());

    pull.onclick = () =>
      fetch(`${CLAWSWAP}/pull`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: "{}",
        credentials: "include",
      });

    // Another device that hasn't signed in gets 401s: show the bar with Sign in, which opens the form.
    fetch(`${CLAWSWAP}/state`, { credentials: "include" })
      .then((r) => {
        if (r.status !== 401 || !bar.hidden) return;
        branch.textContent = "this device isn't signed in";
        bar.querySelector("#clawswap-branches").textContent = "Sign in";
        pull.hidden = true;
        bar.hidden = false;
        keep();
      })
      .catch(() => {}); // clawswap isn't running: no bar

    let doneAt; // the last finished switch's, once known
    const events = new EventSource(`${CLAWSWAP}/events`, { withCredentials: true });
    events.onmessage = (e) => {
      if (bar.hidden) {
        bar.hidden = false;
        keep(); // room at the bottom so the bar doesn't cover the end of the page
      }
      const state = JSON.parse(e.data);
      branch.textContent = state.current?.branch ?? "";
      const run = state.switch;
      const behind = state.upstream?.behind;
      // doneAt goes away while a switch runs, so only a new time means "done": reload then.
      const next = run?.doneAt ?? null;
      if (doneAt !== undefined && next !== null && next !== doneAt) return location.reload();
      if (doneAt === undefined || next !== null) doneAt = next;
      const running = run?.phase === "running";
      pull.disabled = running;
      pull.textContent = running ? `Switching: ${run.step || "…"}` : behind ? `↓ Pull ${behind} new` : "↓ Pull";
    };
  };

  if (document.body) start();
  else addEventListener("DOMContentLoaded", start);
})();
