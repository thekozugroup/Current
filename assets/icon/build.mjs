#!/usr/bin/env node
// Rebuilds every raster icon in this folder from the hand-written SVGs.
//
//   node assets/icon/build.mjs
//
// Needs Node 18 or later and the resvg command-line renderer:
//   cargo install resvg --locked
// Set RESVG=/path/to/resvg if it is not on your PATH.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const resvg = process.env.RESVG ?? "resvg";
const temp = mkdtempSync(join(tmpdir(), "current-icon-"));

/** The drawing meant for a tile of this many pixels. */
const artFor = (px) => (px <= 20 ? "icon-16.svg" : px <= 36 ? "icon-32.svg" : "icon.svg");

/** A square of side `s` at (o, o) with continuous corners, radius 22.5% (Apple's macOS proportion). */
function tilePath(o, s) {
  const r = s * 0.225;
  // Distances from the corner along each edge, in units of r.
  const [a, b, c, d, e, f, g] = [1.528665, 1.088493, 0.868407, 0.631494, 0.074911, 0.372824, 0.16906];
  const corner = [[a, 0], [b, 0], [c, 0], [d, e], [f, g], [g, f], [e, d], [0, c], [0, b], [0, a]];
  // Each corner is entered along one edge and left along the next, clockwise from the top right.
  const place = [
    ([x, y]) => [o + s - x * r, o + y * r],
    ([x, y]) => [o + s - y * r, o + s - x * r],
    ([x, y]) => [o + x * r, o + s - y * r],
    ([x, y]) => [o + y * r, o + x * r],
  ];
  const fmt = (p) => p.map((n) => +n.toFixed(3)).join(" ");
  return (
    place
      .map((to, i) => {
        const p = corner.map((q) => fmt(to(q)));
        return `${i ? "L" : "M"}${p[0]}C${p.slice(1).join(" ")}`;
      })
      .join("") + "Z"
  );
}

/** Light along the tile's rim, brightest at the top. It follows the cut shape, so it cannot live in icon.svg. */
function edgeLight(shape, tile) {
  // Half of the line falls outside the clip, so it shows at half this width.
  const width = Math.max(1.5, tile / 128);
  return `<linearGradient id="edge" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="#FFF" stop-opacity=".5"/><stop offset=".3" stop-color="#FFF" stop-opacity=".1"/>
<stop offset=".8" stop-color="#FFF" stop-opacity=".04"/><stop offset="1" stop-color="#FFF" stop-opacity=".18"/></linearGradient>
<path d="${shape}" fill="none" stroke="url(#edge)" stroke-width="${width}"/>`;
}

/** Renders a `size` px PNG whose tile is `tile` px wide and centred on a transparent canvas. */
function render(size, tile) {
  const art = readFileSync(join(here, artFor(tile)), "utf8");
  const [, viewBox] = art.match(/viewBox="([^"]+)"/);
  const body = art.slice(art.indexOf(">") + 1, art.lastIndexOf("</svg>"));
  const inset = (size - tile) / 2;
  const shape = tilePath(inset, tile);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}">
<clipPath id="tile"><path d="${shape}"/></clipPath>
<g clip-path="url(#tile)"><svg x="${inset}" y="${inset}" width="${tile}" height="${tile}" viewBox="${viewBox}">${body}</svg>
${tile > 36 ? edgeLight(shape, tile) : ""}</g></svg>`;
  const from = join(temp, "in.svg");
  const to = join(temp, "out.png");
  writeFileSync(from, svg);
  execFileSync(resvg, [from, to], { stdio: "inherit" });
  return readFileSync(to);
}

/** Packs PNGs into a Windows .ico (PNG entries, read by Windows Vista and later). */
function ico(entries) {
  const head = Buffer.alloc(6 + 16 * entries.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(entries.length, 4);
  let offset = head.length;
  entries.forEach(({ size, png }, i) => {
    const at = 6 + 16 * i;
    head.writeUInt8(size % 256, at);
    head.writeUInt8(size % 256, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...entries.map((e) => e.png)]);
}

const save = (name, data) => {
  writeFileSync(join(here, name), data);
  console.log(`${name}  ${data.length} bytes`);
};

try {
  // macOS and Linux: 824 of 1024 px, the inset macOS artwork and Flathub's icon grid both use.
  const inset = render(1024, 824);
  save("icon-macos.png", inset);
  save("icon-linux.png", inset);
  // Windows: the tile fills the canvas.
  save("icon-windows.png", render(1024, 1024));
  save("icon.ico", ico([16, 20, 24, 32, 40, 48, 64, 256].map((size) => ({ size, png: render(size, size) }))));
  // Linux hicolor theme sizes. The small tiles sit on whole pixels.
  mkdirSync(join(here, "hicolor"), { recursive: true });
  for (const [size, tile] of [[16, 14], [24, 20], [32, 26], [48, 38], [64, 52], [128, 104], [256, 206], [512, 412]]) {
    save(`hicolor/${size}x${size}.png`, render(size, tile));
  }
} finally {
  rmSync(temp, { recursive: true, force: true });
}
