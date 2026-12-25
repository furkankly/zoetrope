// Rasterises the mark into the favicons: assets/favicon.ico, favicon-96.png and
// apple-touch-icon.png, all copied into web/public by assets/build.sh sync.
//
//   node web/scripts/favicon.mjs       (run from the repo root)
//
// WHY, since the site already shipped a perfectly good SVG favicon: Google
// Search does not support SVG. Its documented list is BMP, GIF, ICO, PNG,
// JPEG, PPM and TIFF, and the site declared `/favicon.svg` and nothing else,
// with no `/favicon.ico` at the root to fall back to — so search results had no
// icon Google could read and showed the default globe instead. Browsers keep
// preferring the SVG (it stays first in the <link> list, and it is the only one
// that stays sharp at any size); these exist for the crawlers and for iOS.
//
// All of them are rendered FROM assets/icon.svg rather than drawn separately,
// for the reason the sync step gives: a second hand-maintained copy of a mark
// ends up a version behind the one it was drawn from.
//
// And all of them are OPAQUE SQUARES, the mark flattened onto its own ground.
// The SVG's rounded <rect> leaves the four corners transparent, which a browser
// tab shows fine and everything else does not: Google draws a search result's
// icon in a light circle and crops an opaque square to fill it, but shows one
// with transparency small, inside the circle, ringed in white; a dashboard
// tile or a light surface shows the corners as white. The corners take the
// mark's own colour, so the square reads as the same mark.

import { readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { Resvg } from "@resvg/resvg-js";
import sharp from "sharp";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "..", "..");

// The mark's own ground (the <rect> in icon.svg, and --ink in the pages).
const INK = "#121212";

const svg = readFileSync(join(REPO, "assets", "icon.svg"), "utf8");

/** The mark at `px` square, as PNG bytes, flattened onto the ink: no alpha. */
async function render(px) {
  const png = new Resvg(svg, { fitTo: { mode: "width", value: px } }).render().asPng();
  return sharp(png).flatten({ background: INK }).png().toBuffer();
}

/**
 * The mark at `px` square as an .ico entry's bitmap: a BITMAPINFOHEADER, the
 * pixels as 32-bit BGRA rows bottom-up, then the 1-bit AND mask (all clear,
 * the pixels being opaque). The header states twice the height, the colour
 * rows and the mask stacked, as the format has always counted it.
 */
async function bitmap(px) {
  const rgba = await sharp(await render(px)).ensureAlpha().raw().toBuffer();
  const header = Buffer.alloc(40);
  const maskRow = Math.ceil(px / 32) * 4;
  header.writeUInt32LE(40, 0); // header size
  header.writeInt32LE(px, 4); // width
  header.writeInt32LE(px * 2, 8); // height: colour rows + mask rows
  header.writeUInt16LE(1, 12); // planes
  header.writeUInt16LE(32, 14); // bits per pixel
  header.writeUInt32LE(0, 16); // BI_RGB, uncompressed
  header.writeUInt32LE(px * px * 4 + maskRow * px, 20); // image size
  const pixels = Buffer.alloc(px * px * 4);
  for (let y = 0; y < px; y++) {
    for (let x = 0; x < px; x++) {
      const from = (y * px + x) * 4;
      const to = ((px - 1 - y) * px + x) * 4; // bottom-up
      pixels[to] = rgba[from + 2]; // B
      pixels[to + 1] = rgba[from + 1]; // G
      pixels[to + 2] = rgba[from]; // R
      pixels[to + 3] = 255; // A
    }
  }
  return Buffer.concat([header, pixels, Buffer.alloc(maskRow * px)]);
}

// ── favicon.ico ───────────────────────────────────────────────────────────────
// Three sizes in one file: 16 and 32 are what a browser tab and a bookmark bar
// actually ask for, and 48 is the size Google rasterises from. Each entry is a
// bitmap, the encoding the format started with, rather than the PNG entries
// Windows Vista added: browsers read either, but the readers that fetch a
// site's icon from outside it (dashboards, link previews, crawlers' own
// decoders) do not all read PNG entries, and every one reads a bitmap.
const ICO_SIZES = [16, 32, 48];

function ico(images) {
  const HEADER = 6;
  const ENTRY = 16;
  const header = Buffer.alloc(HEADER);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // 1 = icon (2 would be a cursor)
  header.writeUInt16LE(images.length, 4);

  let offset = HEADER + ENTRY * images.length;
  const entries = images.map(({ size, data }) => {
    const e = Buffer.alloc(ENTRY);
    // 0 means 256 in this field; nothing here is that big, but the rule is the
    // reason the field is a single byte and worth not tripping over later.
    e.writeUInt8(size === 256 ? 0 : size, 0);
    e.writeUInt8(size === 256 ? 0 : size, 1);
    e.writeUInt8(0, 2); // palette size, 0 for truecolour
    e.writeUInt8(0, 3); // reserved
    e.writeUInt16LE(1, 4); // colour planes
    e.writeUInt16LE(32, 6); // bits per pixel
    e.writeUInt32LE(data.length, 8);
    e.writeUInt32LE(offset, 12);
    offset += data.length;
    return e;
  });

  return Buffer.concat([header, ...entries, ...images.map((i) => i.data)]);
}

const icoBuf = ico(await Promise.all(ICO_SIZES.map(async (size) => ({ size, data: await bitmap(size) }))));
writeFileSync(join(REPO, "assets", "favicon.ico"), icoBuf);

// ── favicon-96.png ────────────────────────────────────────────────────────────
// Google asks for a square of at least 8x8 but renders it on surfaces well
// above 48, so it is handed something bigger than the .ico's largest entry to
// downscale from rather than an icon it has to blow up.
const png96 = await render(96);
writeFileSync(join(REPO, "assets", "favicon-96.png"), png96);

// ── apple-touch-icon.png ──────────────────────────────────────────────────────
// 180x180 is the iPhone home-screen size. iOS applies its own corner mask, and
// transparent corners would composite against black — a dark ring around a
// dark icon — which the flattening in render() already rules out.
const apple = await render(180);
writeFileSync(join(REPO, "assets", "apple-touch-icon.png"), apple);

console.log(
  `favicon.ico ${ICO_SIZES.join("/")} (${icoBuf.length} bytes), ` +
    `favicon-96.png (${png96.length} bytes), ` +
    `apple-touch-icon.png 180 (${apple.length} bytes) -> assets/`,
);
