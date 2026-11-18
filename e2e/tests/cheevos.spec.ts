// RetroAchievements: a fake Web API on 127.0.0.1, a ROM with a known hash, the login in the
// settings screen, and the achievements block of the game sheet with badges through the protocol.

import { createHash } from "node:crypto";
import { createServer, type Server } from "node:http";
import { expect, test, type Gu } from "../app";
import { png } from "../fixture";

function crc32(buf: Buffer): number {
  let c = 0xffffffff;
  for (const b of buf) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  return (c ^ 0xffffffff) >>> 0;
}

/** A ZIP with one stored entry: enough for the ROM reader and for the game hash. */
function zip(name: string, data: Buffer): Buffer {
  const crc = crc32(data);
  const n = Buffer.from(name, "utf8");
  const local = Buffer.alloc(30);
  local.writeUInt32LE(0x04034b50, 0);
  local.writeUInt16LE(20, 4);
  local.writeUInt16LE(0x0800, 6);
  local.writeUInt32LE(crc, 14);
  local.writeUInt32LE(data.length, 18);
  local.writeUInt32LE(data.length, 22);
  local.writeUInt16LE(n.length, 26);
  const central = Buffer.alloc(46);
  central.writeUInt32LE(0x02014b50, 0);
  central.writeUInt16LE(20, 4);
  central.writeUInt16LE(20, 6);
  central.writeUInt16LE(0x0800, 8);
  central.writeUInt32LE(crc, 16);
  central.writeUInt32LE(data.length, 20);
  central.writeUInt32LE(data.length, 24);
  central.writeUInt16LE(n.length, 28);
  central.writeUInt32LE(0, 42);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(1, 8);
  end.writeUInt16LE(1, 10);
  end.writeUInt32LE(central.length + n.length, 12);
  end.writeUInt32LE(local.length + n.length + data.length, 16);
  return Buffer.concat([local, n, data, central, n, end]);
}

const rom = Buffer.from("GameUnite achievement test ROM", "utf8");
const romHash = createHash("md5").update(rom).digest("hex");
const badge = png(8, 8, [200, 60, 60]);
const port = 43991;
const site = `http://127.0.0.1:${port}`;
let server: Server | undefined;

test.use({
  env: { GU_TEST_RA_SITE: site, GU_TEST_SECRETS: "1" },
  roms: { "snes/Super Metroid (Europe).zip": zip("metroid.sfc", rom) },
});

test.beforeAll(async () => {
  server = createServer((req, res) => {
    const url = req.url ?? "";
    if (url.startsWith("/API/API_GetGameList.php")) {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify([{ ID: 228, Title: "Super Metroid", Hashes: [romHash] }]));
    } else if (url.startsWith("/API/API_GetGameInfoAndUserProgress.php")) {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(
        JSON.stringify({
          ID: 228,
          Title: "Super Metroid",
          NumAchievements: 2,
          NumAwardedToUser: 1,
          Achievements: {
            1: {
              ID: 1,
              Title: "Premier pas",
              Description: "Atteins la surface",
              Points: 5,
              BadgeName: "00001",
              DateEarned: "2026-11-01 10:00:00",
              DisplayOrder: 1,
            },
            2: {
              ID: 2,
              Title: "Explorateur",
              Description: "Trouve la sortie",
              Points: 10,
              BadgeName: "00002",
              DisplayOrder: 2,
            },
          },
        }),
      );
    } else if (url === "/dorequest.php") {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ Success: true, User: "me", Token: "tok" }));
    } else if (url === "/Badge/00001.png" || url === "/Badge/00002.png") {
      res.writeHead(200, { "content-type": "image/png", "content-length": String(badge.length) });
      res.end(badge);
    } else {
      res.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve, reject) => {
    server!.once("error", reject);
    server!.listen(port, "127.0.0.1", resolve);
  });
});

test.afterAll(async () => {
  await new Promise<void>((resolve) => server?.close(() => resolve()) ?? resolve());
});

async function typeSecret(gu: Gu, text: string): Promise<void> {
  await expect(gu.page.locator(".text-modal")).toBeVisible();
  await gu.page.locator(".text-modal .key[data-key='clear']").click();
  for (const ch of text) await gu.char(ch);
  await gu.page.locator(".text-modal .key.ok").click();
}

test.describe("succès RetroAchievements", () => {
  test("connexion, fiche et badges", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    await gu.view.locator('.set-sec[data-sec="cheevos"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="login"]').click();
    // The sign-in opens on the phone's QR code first (49ef3e8): type on this device instead.
    await gu.modal.getByRole("button", { name: "Taper ici plutôt" }).click();

    await gu.typeText("me");
    await gu.typeText("webapi-key");
    await typeSecret(gu, "password");

    await expect
      .poll(() => gu.invoke("cheevos_account"), { timeout: 10_000 })
      .toBe("me");
    await expect(gu.view.locator(".set-item.info small")).toHaveText("me");

    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.view.locator('.fx[data-name="Super Metroid"]').click();

    const block = gu.page.locator(".sect.cheevos");
    await expect(block).toBeVisible({ timeout: 15_000 });
    await expect(block.locator(".sum")).toHaveText("1 / 2 · 5 / 15 points");
    const badges = block.locator(".ach-badge");
    await expect(badges).toHaveCount(2);
    await expect
      .poll(() =>
        badges
          .locator("img")
          .first()
          .evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0),
      )
      .toBe(true);
  });
});
