// Installing an emulator from a test catalogue served on 127.0.0.1: the real gameunite.exe,
// a fake ZIP, and the file it leaves in the portable data folder.

import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BRIDGE, expect, test, type Gu } from "../app";

function crc32(buf: Buffer): number {
  let c = 0xffffffff;
  for (const b of buf) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  return (c ^ 0xffffffff) >>> 0;
}

/** A ZIP with `entries`, stored (no compression); enough for the installer's reader. */
function zip(entries: { name: string; data: Buffer }[]): Buffer {
  const local: Buffer[] = [];
  const central: Buffer[] = [];
  let offset = 0;
  for (const e of entries) {
    const name = Buffer.from(e.name, "utf8");
    const crc = crc32(e.data);
    const header = Buffer.alloc(30);
    header.writeUInt32LE(0x04034b50, 0);
    header.writeUInt16LE(20, 4);
    header.writeUInt16LE(0x0800, 6);
    header.writeUInt16LE(0, 8);
    header.writeUInt16LE(0, 10);
    header.writeUInt16LE(0, 12);
    header.writeUInt32LE(crc, 14);
    header.writeUInt32LE(e.data.length, 18);
    header.writeUInt32LE(e.data.length, 22);
    header.writeUInt16LE(name.length, 26);
    header.writeUInt16LE(0, 28);
    local.push(header, name, e.data);

    const dir = Buffer.alloc(46);
    dir.writeUInt32LE(0x02014b50, 0);
    dir.writeUInt16LE(20, 4);
    dir.writeUInt16LE(20, 6);
    dir.writeUInt16LE(0x0800, 8);
    dir.writeUInt16LE(0, 10);
    dir.writeUInt16LE(0, 12);
    dir.writeUInt16LE(0, 14);
    dir.writeUInt32LE(crc, 16);
    dir.writeUInt32LE(e.data.length, 20);
    dir.writeUInt32LE(e.data.length, 24);
    dir.writeUInt16LE(name.length, 28);
    dir.writeUInt16LE(0, 30);
    dir.writeUInt16LE(0, 32);
    dir.writeUInt16LE(0, 34);
    dir.writeUInt16LE(0, 36);
    dir.writeUInt32LE(0, 38);
    dir.writeUInt32LE(offset, 42);
    central.push(dir, name);
    offset += header.length + name.length + e.data.length;
  }
  const centralSize = central.reduce((n, b) => n + b.length, 0);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(centralSize, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);
  return Buffer.concat([...local, ...central, end]);
}

const archive = zip([{ name: "fake/fake.exe", data: Buffer.from("fake emulator\n") }]);
const sha256 = createHash("sha256").update(archive).digest("hex");
const root = mkdtempSync(join(tmpdir(), "gu-catalog-"));
let cataloguePath = "";
let server: Server | undefined;

const testEnv = {
  get GU_TEST_CATALOG(): string {
    return cataloguePath;
  },
};

test.use({ env: testEnv });

test.beforeAll(async () => {
  server = createServer((req, res) => {
    if (req.url === "/fake.zip") {
      res.writeHead(200, { "content-type": "application/zip", "content-length": String(archive.length) });
      res.end(archive);
    } else {
      res.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve, reject) => {
    server!.once("error", reject);
    server!.listen(0, "127.0.0.1", resolve);
  });
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("the local server has no port");
  const base = `http://127.0.0.1:${address.port}`;
  cataloguePath = join(root, "catalog.json");
  writeFileSync(
    cataloguePath,
    JSON.stringify({
      catalogVersion: 1,
      emulators: [
        {
          id: "fake",
          name: "Fake Emulator",
          systems: [],
          license: "MIT",
          licenseUrl: `${base}/license`,
          homepage: `${base}/`,
          policy: "direct",
          policyNote: "Test catalogue",
          "windows-x64": {
            version: "1.0",
            url: `${base}/fake.zip`,
            sha256,
            size: archive.length,
            archive: "zip",
            root: "fake",
            exe: "fake.exe",
            portable: [],
          },
        },
      ],
    }),
  );
});

test.afterAll(async () => {
  await new Promise<void>((resolve) => server?.close(() => resolve()) ?? resolve());
  rmSync(root, { recursive: true, force: true });
});

async function openEmulators(gu: Gu): Promise<void> {
  await gu.nav("menu");
  await gu.pick("Réglages…");
  await expect(gu.view.locator(".settings")).toBeVisible();
  await gu.view.locator('.set-sec[data-sec="emulators"]').click();
  await expect(gu.view.locator('.set-sec[data-sec="emulators"]')).toHaveClass(/\bon\b/);
  await gu.view.locator('.set-panel .set-item[data-item="list"]').click();
}

test.describe("émulateurs", () => {
  test("installer un émulateur depuis un catalogue local", async ({ gu }) => {
    // macOS installs into /Applications (nothing redirects it to the test folder) and
    // opens the app once: never on the developer's Mac. Windows installs under the data folder.
    test.skip(BRIDGE, "the macOS install writes to /Applications");
    await openEmulators(gu);
    const row = gu.view.locator('.set-item[data-emu="fake"]');
    await expect(row).toBeVisible();
    await row.click();
    const install = gu.view.locator('[data-emu-action="install"]');
    await expect(install).toBeVisible();
    await install.click();
    await expect(gu.view.locator(".meta .dot")).toContainText("Installé par GameUnite · 1.0", { timeout: 30_000 });
    await expect
      .poll(() => existsSync(join(gu.fx.data, "emulators", "fake", "fake.exe")), { timeout: 30_000 })
      .toBe(true);
  });
});
