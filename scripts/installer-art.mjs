// Draws the pictures of the Windows installers into apps/desktop-shell/installer.
// Run after a change of the icon: node scripts/installer-art.mjs [folder for PNG previews]
// Needs Microsoft Edge. The installers want 24-bit BMP files of exactly these sizes.
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "apps/desktop-shell/installer");
const previews = process.argv[2];

// The mark of apps/desktop-shell/icons/icon.svg, without its tile.
const mark = (size, sides = "#fff", flap = "#bfe0ff") => `
  <svg width="${size}" height="${(size * 432) / 608}" viewBox="208 298 608 432" aria-hidden="true">
    <g fill="none" stroke-width="76" stroke-linecap="round" stroke-linejoin="round">
      <path d="M248 690V338L512 690 776 338V690" stroke="${sides}"/>
      <path d="M404 338 512 482 620 338" stroke="${flap}"/>
    </g>
  </svg>`;

const base = `
  * { margin: 0; box-sizing: border-box; }
  body { overflow: hidden; font-family: "Segoe UI Variable Display", "Segoe UI", sans-serif; }
  .blue {
    position: relative; overflow: hidden; color: #fff;
    background: linear-gradient(165deg, #2a8de0 0%, #0f6cbd 45%, #0a4a87 100%);
  }
  .blue::before, .blue::after {
    content: ""; position: absolute; border-radius: 50%; filter: blur(2px);
  }
  .blue::before { width: 260px; height: 260px; right: -120px; top: -90px;
    background: radial-gradient(circle, #ffffff2e, #ffffff00 70%); }
  .blue::after { width: 240px; height: 240px; left: -110px; bottom: -100px;
    background: radial-gradient(circle, #6cb0f340, #6cb0f300 70%); }
  .word { font-weight: 600; letter-spacing: .28em; }
`;

/** The left of the welcome and finish pages. The installer writes its text to the right. */
const side = (width, height) => `
  <div class="blue" style="width:${width}px;height:${height}px;display:flex;flex-direction:column;
    align-items:center;padding-top:${Math.round(height * 0.24)}px">
    ${mark(78)}
    <div class="word" style="margin-top:22px;font-size:15px;padding-left:.28em">VELORA</div>
    <div style="margin-top:8px;font-size:11.5px;color:#d3e7fa">Email, Reimagined.</div>
    <div style="position:absolute;bottom:18px;font-size:10px;color:#a9cdef;letter-spacing:.02em">
      Private · Local-first
    </div>
  </div>`;

const pictures = {
  // NSIS: the welcome and finish pages.
  "nsis-sidebar.bmp": { width: 164, height: 314, html: side(164, 314) },
  // NSIS: the top of the other pages, at their left.
  "nsis-header.bmp": {
    width: 150,
    height: 57,
    html: `<div style="width:150px;height:57px;background:#fff;display:flex;align-items:center;
      justify-content:center;gap:9px;color:#141a24">
      ${mark(30, "#0f6cbd", "#6cb0f3")}
      <span class="word" style="font-size:13px">VELORA</span></div>`,
  },
  // WiX: the welcome and finish pages. Only the left 164 pixels are not covered by text.
  "wix-dialog.bmp": {
    width: 493,
    height: 312,
    html: `<div style="display:flex;width:493px;height:312px;background:#fff">
      ${side(164, 312)}
      <div style="flex:1;background:linear-gradient(180deg,#fff 70%,#f4f6fa)"></div></div>`,
  },
  // WiX: the top of the other pages. Their title is written on the left.
  "wix-banner.bmp": {
    width: 493,
    height: 58,
    html: `<div style="position:relative;width:493px;height:58px;background:#fff">
      <div style="position:absolute;right:0;top:0;bottom:0;width:150px;
        background:linear-gradient(90deg,#ffffff00,#e1ecf9)"></div>
      <div style="position:absolute;right:16px;top:50%;translate:0 -50%">
        ${mark(40, "#0f6cbd", "#6cb0f3")}</div></div>`,
  },
};

/** Encodes RGBA pixels as a 24-bit, bottom-up BMP. */
function bmp(width, height, rgba) {
  const row = Math.ceil((width * 3) / 4) * 4;
  const size = 54 + row * height;
  const file = Buffer.alloc(size);
  file.write("BM", 0, "ascii");
  file.writeUInt32LE(size, 2);
  file.writeUInt32LE(54, 10);
  file.writeUInt32LE(40, 14);
  file.writeInt32LE(width, 18);
  file.writeInt32LE(height, 22);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  file.writeUInt32LE(row * height, 34);
  file.writeInt32LE(2835, 38);
  file.writeInt32LE(2835, 42);
  for (let y = 0; y < height; y += 1) {
    const at = 54 + (height - 1 - y) * row;
    for (let x = 0; x < width; x += 1) {
      const from = (y * width + x) * 4;
      file[at + x * 3] = rgba[from + 2];
      file[at + x * 3 + 1] = rgba[from + 1];
      file[at + x * 3 + 2] = rgba[from];
    }
  }
  return file;
}

const browser = await chromium.launch({ channel: "msedge" });
try {
  await mkdir(out, { recursive: true });
  for (const [name, { width, height, html }] of Object.entries(pictures)) {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.setContent(`<!doctype html><style>${base}</style>${html}`);
    const png = await page.screenshot({ type: "png" });
    // The browser decodes its own picture, so no image library is needed here.
    const pixels = await page.evaluate(
      async ([data, w, h]) => {
        const image = new Image();
        image.src = `data:image/png;base64,${data}`;
        await image.decode();
        const canvas = Object.assign(document.createElement("canvas"), { width: w, height: h });
        const context = canvas.getContext("2d");
        context.drawImage(image, 0, 0);
        return Array.from(context.getImageData(0, 0, w, h).data);
      },
      [png.toString("base64"), width, height],
    );
    await writeFile(join(out, name), bmp(width, height, pixels));
    if (previews) await writeFile(join(previews, name.replace(".bmp", ".png")), png);
    await page.close();
    console.log(`${name} ${width}x${height}`);
  }
} finally {
  await browser.close();
}
