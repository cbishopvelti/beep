/* Draws Beep Test's icon, the Rings logo, everywhere it's used, from one
   geometry: three rings as on the phone's Test page (outside in: the level,
   a segment per shuttle in the heart rate zones' colours; the shuttle being
   run; the whole test) with a heart in the middle.

     node tools/icon.js

   writes
     app.png        the App Loader's icon: 48x48, smooth, on a round plate
     app-icon.js    the watch's launcher icon: 48 px in the Bangle.js 2's
                    8 colours, drawn pixel by pixel (no tracks: there's no
                    grey to draw them in), transparent outside the plate
     android/app/src/main/res/drawable/ic_launcher_foreground.xml
     android/app/src/main/res/drawable/ic_launcher_monochrome.xml
     android/app/src/main/res/drawable/ic_notification.xml
     android/app/src/main/res/values/ic_launcher_background.xml

   The phone's drawing is on Android's 108 dp adaptive icon canvas, inside
   its 66 dp safe zone. No dependencies. */
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const ROOT = path.join(__dirname, "..");
const RES = path.join(ROOT, "android/app/src/main/res");

const BG = "#17191E", TRACK = "#2C3038", RED = "#E5484D";
const CX = 54, R = [27, 20.5, 14], W = 4.9;
// The outer ring's six shuttles: the zones, coolest first, clockwise from the top.
const OUTER = ["#4F7CFF", "#37B24D", "#A8C232", "#E8C21C", "#F08A24", "#E5484D"];
const MID = { color: "#A8C232", to: 215 }, INNER = { color: "#4F7CFF", to: 120 };
// A heart 10 units wide about (0,0), scaled by HS and centred at (CX, HY).
const HEART = "M0,3.6C-1.2,2.6 -5,0 -5,-2.6C-5,-4.3 -3.7,-5.5 -2.2,-5.5C-1.2,-5.5 -0.4,-5 0,-4.2" +
  "C0.4,-5 1.2,-5.5 2.2,-5.5C3.7,-5.5 5,-4.3 5,-2.6C5,0 1.2,2.6 0,3.6Z";
const HS = 1.4, HY = 54.5;

/* Angles in degrees, clockwise from 12 o'clock. */
const rad = d => (d - 90) * Math.PI / 180, f = n => +n.toFixed(2);
function arc(r, a0, a1) {
  const p = a => [f(CX + r * Math.cos(rad(a))), f(CX + r * Math.sin(rad(a)))];
  const [x0, y0] = p(a0), [x1, y1] = p(a1);
  return `M${x0},${y0}A${r},${r} 0,${a1 - a0 > 180 ? 1 : 0},1 ${x1},${y1}`;
}
const circle = r => `M${CX - r},${CX}A${r},${r} 0,1,1 ${CX + r},${CX}A${r},${r} 0,1,1 ${CX - r},${CX}`;

/* What's drawn: [radius, from, to, colour, round ends] */
const STROKES = [
  ...OUTER.map((c, i) => [R[0], i * 60 + 3, i * 60 + 57, c, false]),
  [R[1], 0, MID.to, MID.color, true],
  [R[2], 0, INNER.to, INNER.color, true],
];

/* ---- Android vector drawables ---- */
function vector({ mono, size, viewport, shift, comment }) {
  const col = c => mono ? "#FFFFFFFF" : c;
  const p = (d, c, round, pad = "        ") =>
    `${pad}<path\n${pad}    android:pathData="${d}"\n${pad}    android:strokeColor="${c}"\n` +
    `${pad}    android:strokeWidth="${W}"${round ? `\n${pad}    android:strokeLineCap="round"` : ""} />\n`;
  let s = `<?xml version="1.0" encoding="utf-8"?>\n<!-- ${comment}\n     Written by tools/icon.js: change it there. -->\n`;
  s += `<vector xmlns:android="http://schemas.android.com/apk/res/android"\n    android:width="${size}dp"\n` +
    `    android:height="${size}dp"\n    android:viewportWidth="${viewport}"\n    android:viewportHeight="${viewport}">\n`;
  s += `    <group\n        android:translateX="${shift}"\n        android:translateY="${shift}">\n`;
  s += "        <!-- The rings' tracks, outside in: the level, the shuttle, the whole test. -->\n";
  R.forEach(r => s += p(circle(r), mono ? "#55FFFFFF" : TRACK, false));
  s += "        <!-- The level's shuttles, in the heart rate zones' colours; the shuttle\n" +
    "             being run; the test so far. -->\n";
  STROKES.forEach(([r, a0, a1, c, round]) => s += p(arc(r, a0, a1), col(c), round));
  s += `        <!-- Heart rate. -->\n        <group\n            android:translateX="${CX}"\n` +
    `            android:translateY="${HY}"\n            android:scaleX="${HS}"\n            android:scaleY="${HS}">\n` +
    `            <path\n                android:fillColor="${col(RED)}"\n                android:pathData="${HEART}" />\n` +
    "        </group>\n    </group>\n</vector>\n";
  return s;
}

/* ---- A small rasteriser, for app.png ---- */
const hex = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16));
/* The heart as a polygon (its curves cut into short lines). */
const HEART_POLY = (() => {
  const nums = HEART.match(/-?[\d.]+/g).map(Number), pts = [[nums[0], nums[1]]];
  for (let i = 2; i + 5 < nums.length; i += 6) {
    const [x0, y0] = pts[pts.length - 1], [x1, y1, x2, y2, x3, y3] = nums.slice(i, i + 6);
    for (let t = 1; t <= 16; t++) {
      const u = t / 16, v = 1 - u;
      pts.push([v * v * v * x0 + 3 * v * v * u * x1 + 3 * v * u * u * x2 + u * u * u * x3,
        v * v * v * y0 + 3 * v * v * u * y1 + 3 * v * u * u * y2 + u * u * u * y3]);
    }
  }
  return pts.map(([x, y]) => [CX + x * HS, HY + y * HS]);
})();
function inPoly(x, y, poly) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i], [xj, yj] = poly[j];
    if ((yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
/* The colour at a point of the 108 canvas, or null outside the plate. */
function colourAt(x, y) {
  const dx = x - CX, dy = y - CX, d = Math.hypot(dx, dy);
  if (d > 36) return null; // the round plate: the 72 a launcher shows
  if (inPoly(x, y, HEART_POLY)) return RED;
  let a = Math.atan2(dx, -dy) * 180 / Math.PI;
  if (a < 0) a += 360;
  let out = BG;
  for (const r of R) if (Math.abs(d - r) <= W / 2) out = TRACK;
  for (const [r, a0, a1, c, round] of STROKES) {
    if (Math.abs(d - r) <= W / 2 && a >= a0 && a <= a1) return c;
    if (round) for (const e of [a0, a1]) {
      const ex = CX + r * Math.cos(rad(e)), ey = CX + r * Math.sin(rad(e));
      if (Math.hypot(x - ex, y - ey) <= W / 2) return c;
    }
  }
  return out;
}
/* 48x48 RGBA of the middle 72 of the canvas, 8x8 samples a pixel. */
function smooth48() {
  const N = 48, S = 8, scale = 72 / N, out = Buffer.alloc(N * N * 4);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const acc = [0, 0, 0, 0];
    for (let j = 0; j < S; j++) for (let i = 0; i < S; i++) {
      const c = colourAt(18 + (x + (i + 0.5) / S) * scale, 18 + (y + (j + 0.5) / S) * scale);
      if (!c) continue;
      const [r, g, b] = hex(c);
      acc[0] += r; acc[1] += g; acc[2] += b; acc[3]++;
    }
    const o = (y * N + x) * 4;
    if (acc[3]) for (let k = 0; k < 3; k++) out[o + k] = Math.round(acc[k] / acc[3]);
    out[o + 3] = Math.round(255 * acc[3] / (S * S));
  }
  return out;
}
const CRC = new Int32Array(256).map((_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});
function png(rgba, w, h) {
  const crc = buf => { let c = -1; for (const b of buf) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8); return (c ^ -1) >>> 0; };
  const chunk = (type, data) => {
    const t = Buffer.concat([Buffer.from(type), data]), len = Buffer.alloc(4), c = Buffer.alloc(4);
    len.writeUInt32BE(data.length); c.writeUInt32BE(crc(t));
    return Buffer.concat([len, t, c]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 6;
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) rgba.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

/* ---- The watch's icon, pixel by pixel ---- */
/* Bangle.js 2 colours as its 3 bit images hold them: red 4, green 2, blue 1. */
const WCOL = { K: 0, B: 1, G: 2, C: 3, R: 4, Y: 6 };
const TRANSPARENT = 5; // magenta, not used
function watchPixels() {
  const N = 48, px = Array.from({ length: N }, () => Array(N).fill("."));
  const rings = [ // [inner radius, outer radius, [[from, to, colour]]]
    [18, 22.4, [[4, 56, "B"], [64, 116, "C"], [124, 176, "G"], [184, 236, "Y"], [244, 296, "Y"], [304, 356, "R"]]],
    [12.2, 16.2, [[0, 215, "G"]]],
    [6.4, 10.4, [[0, 120, "C"]]],
  ];
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const dx = x + 0.5 - 24, dy = y + 0.5 - 24, d = Math.hypot(dx, dy);
    let a = Math.atan2(dx, -dy) * 180 / Math.PI;
    if (a < 0) a += 360;
    if (d < 23.5) px[y][x] = "K"; // leaves the top and bottom rows empty
    for (const [r0, r1, segs] of rings) if (d >= r0 && d <= r1)
      for (const [a0, a1, c] of segs) if (a >= a0 && a <= a1) px[y][x] = c;
  }
  [".XX...XX.",
   "XXXX.XXXX",
   "XXXXXXXXX",
   ".XXXXXXX.",
   "..XXXXX..",
   "...XXX...",
   "....X...."].forEach((row, j) => [...row].forEach((ch, i) => { if (ch == "X") px[20 + j][19 + i] = "R"; }));
  return px.map(r => r.join(""));
}
/* An Espruino image: width, height, bpp + 128 (has a transparent colour),
   that colour, then the pixels packed 3 bits each, most significant first. */
function watchImage(rows) {
  const w = rows[0].length, h = rows.length, bits = Buffer.alloc(Math.ceil(w * h * 3 / 8));
  rows.join("").split("").forEach((ch, n) => {
    const c = ch == "." ? TRANSPARENT : WCOL[ch], a = (n * 3) >> 3, shift = (n * 3) & 7;
    bits[a] |= (c << (8 - shift)) >> 3;
    if (a + 1 < bits.length) bits[a + 1] |= ((c << (16 - shift)) >> 3) & 255;
  });
  return Buffer.concat([Buffer.from([w, h, 3 + 128, TRANSPARENT]), bits]);
}

if (require.main === module) {
  const write = (file, data) => { fs.writeFileSync(path.join(ROOT, file), data); console.log("wrote", file); };
  write("app.png", png(smooth48(), 48, 48));
  // 48x46, without the empty top and bottom rows: on one line, as BangleApps'
  // checks want it, that keeps the Web IDE installer's line under 1200 characters.
  const img = watchImage(watchPixels().slice(1, 47)).toString("base64");
  write("app-icon.js", `atob("${img}")\n`);
  write("android/app/src/main/res/drawable/ic_launcher_foreground.xml", vector({
    mono: false, size: 108, viewport: 108, shift: 0,
    comment: "The adaptive launcher icon's mark, the Rings logo: the Test page's three\n" +
      "     rings with a heart in the middle, inside the 66 dp safe zone of the 108 dp\n     canvas.",
  }));
  write("android/app/src/main/res/drawable/ic_launcher_monochrome.xml", vector({
    mono: true, size: 108, viewport: 108, shift: 0,
    comment: "The launcher icon's mark in one colour, with faint tracks, for Android 13's\n     themed icons.",
  }));
  write("android/app/src/main/res/drawable/ic_notification.xml", vector({
    mono: true, size: 24, viewport: 72, shift: -18,
    comment: "The notification icon (WatchService's): the launcher icon's mark in white,\n     which Android tints.",
  }));
  write("android/app/src/main/res/values/ic_launcher_background.xml",
    `<?xml version="1.0" encoding="utf-8"?>\n<!-- Written by tools/icon.js: change it there. -->\n<resources>\n` +
    `    <color name="ic_launcher_background">${BG}</color>\n</resources>\n`);
}

module.exports = { watchPixels, smooth48 };
