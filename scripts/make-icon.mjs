// Writes src-tauri/icons/source.png (1024×1024): rounded dark square, violet gradient, white "play" triangle.
import { deflateSync, crc32 } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";

const N = 1024;
const R = 200;
const rowLen = N * 4 + 1;
const px = Buffer.alloc(rowLen * N);

const side = (x, y, ax, ay, bx, by) => (x - bx) * (ay - by) - (ax - bx) * (y - by);
function inTriangle(x, y) {
  const [ax, ay, bx, by, cx, cy] = [390, 300, 390, 724, 760, 512];
  const d1 = side(x, y, ax, ay, bx, by);
  const d2 = side(x, y, bx, by, cx, cy);
  const d3 = side(x, y, cx, cy, ax, ay);
  const neg = d1 < 0 || d2 < 0 || d3 < 0;
  const pos = d1 > 0 || d2 > 0 || d3 > 0;
  return !(neg && pos);
}

for (let y = 0; y < N; y++) {
  const row = y * rowLen;
  px[row] = 0; // filter: none
  for (let x = 0; x < N; x++) {
    const o = row + 1 + x * 4;
    const dx = Math.max(R - x, 0, x - (N - 1 - R));
    const dy = Math.max(R - y, 0, y - (N - 1 - R));
    if (dx * dx + dy * dy > R * R) continue; // transparent corner
    const t = (x + y) / (2 * N);
    let [r, g, b] = [Math.round(22 + 70 * t), Math.round(18 + 24 * t), Math.round(42 + 120 * t)];
    if (inTriangle(x, y)) [r, g, b] = [245, 245, 247];
    px[o] = r;
    px[o + 1] = g;
    px[o + 2] = b;
    px[o + 3] = 255;
  }
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body) >>> 0);
  return Buffer.concat([len, body, crc]);
}

const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(N, 0);
ihdr.writeUInt32BE(N, 4);
ihdr[8] = 8; // bit depth
ihdr[9] = 6; // RGBA
mkdirSync("src-tauri/icons", { recursive: true });
writeFileSync(
  "src-tauri/icons/source.png",
  Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(px)),
    chunk("IEND", Buffer.alloc(0)),
  ]),
);
console.log("src-tauri/icons/source.png");
