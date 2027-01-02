// Beep Test widget: shows level.shuttle and heart rate while a test is running
// (and the seconds to the start while one counts down)
(function () {
  var timer;
  function active() { return global.beepTest && global.beepTest.active(); }
  function draw() {
    if (!active()) return;
    var s = global.beepTest.status(), x = this.x, y = this.y;
    g.reset().clearRect(x, y, x + 29, y + 23);
    g.setFont("6x8").setFontAlign(0, -1);
    // in the countdown, the seconds to the start
    // (intervals: the time left in the hard part or the recovery)
    var c = Math.ceil(s.left), m = Math.floor(c / 60);
    g.drawString(s.t < 0 ? "in " + Math.ceil(-s.t) : s.iv ? m + ":" + ("0" + (c - m * 60)).slice(-2) : s.level + "." + (s.shuttle + 1), x + 15, y + 3);
    // little heart
    g.setColor(g.theme.dark ? "#f44" : "#c00");
    g.fillCircle(x + 3, y + 15, 2).fillCircle(x + 7, y + 15, 2).fillPoly([x + 1, y + 16, x + 9, y + 16, x + 5, y + 20]);
    g.setColor(g.theme.fg).setFontAlign(-1, -1).drawString(s.bpm > 0 ? Math.round(s.bpm) : "--", x + 12, y + 13);
  }
  function update() {
    var on = active();
    var w = on ? 30 : 0;
    if (on && !timer) timer = setInterval(function () { WIDGETS.beeptest.draw(WIDGETS.beeptest); }, 1000);
    if (!on && timer) { clearInterval(timer); timer = undefined; }
    if (WIDGETS.beeptest.width != w) {
      WIDGETS.beeptest.width = w;
      Bangle.drawWidgets();
    }
  }
  WIDGETS.beeptest = { area: "tl", width: 0, draw: draw, update: update };
  // Tap the widget (on the clock or any other app) to go back to the test.
  // The app sets inApp so a tap there doesn't reload it.
  Bangle.on("touch", function (b, e) {
    var w = WIDGETS.beeptest;
    if (!w || w.inApp || !w.width || w.x === undefined || !e || !active()) return;
    if (e.x >= w.x - 8 && e.x < w.x + w.width + 8 && e.y >= w.y && e.y < w.y + 32) load("beeptest.app.js");
  });
  if (active()) {
    WIDGETS.beeptest.width = 30;
    timer = setInterval(function () { WIDGETS.beeptest.draw(WIDGETS.beeptest); }, 1000);
  }
})();
