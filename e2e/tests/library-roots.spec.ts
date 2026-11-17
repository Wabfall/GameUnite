import { expect, test, type Gu } from "../app";

// Library roots (standalone S1) and the import from another frontend (standalone S5), from
// the settings screen down to the library.

async function openLibrarySettings(gu: Gu): Promise<void> {
  await gu.nav("menu");
  await gu.pick("Réglages…");
  await gu.view.locator('.set-sec[data-sec="library"]').click();
  await expect(gu.view.locator('.set-sec[data-sec="library"]')).toHaveClass(/\bon\b/);
}

const item = (gu: Gu, id: string) => gu.view.locator(`.set-panel .set-item[data-item="${id}"]`).first();

type Summary = { id: number; name: string };

/** The SNES games of the library, as the core lists them. */
const snesGames = (gu: Gu) => gu.invoke<Summary[]>("list_games", { query: { system: "snes", limit: 500 } }).catch(() => [] as Summary[]);

/** The description of the SNES game whose name contains `name` ("" when none). */
async function snesDescription(gu: Gu, name: string): Promise<string> {
  const g = (await snesGames(gu)).find((x) => x.name.includes(name));
  if (!g) return "";
  const d = await gu.invoke<{ description: string | null } | null>("game", { id: g.id });
  return d?.description ?? "";
}

test.describe("library roots", () => {
  test.use({
    // A folder whose name is no system and whose `.zip` could be any console.
    roms: { "Divers/Mystery Quest.zip": "test rom Mystery Quest" },
  });

  test("the ROM folder is listed with its games", async ({ gu }) => {
    await openLibrarySettings(gu);
    await item(gu, "roots").click();
    const root = gu.view.locator(".set-item[data-root]").first();
    await expect(root).toBeVisible();
    await expect(root).toContainText(gu.fx.roms);
    await expect(root).toContainText(/\d+ jeux/);
  });

  test("an unknown folder is listed, and fixing it puts its game in that console", async ({ gu }) => {
    await openLibrarySettings(gu);
    await expect(item(gu, "unrecognised")).toContainText("1");
    await item(gu, "unrecognised").click();
    const row = gu.view.locator(".set-item[data-unknown]");
    await expect(row).toHaveCount(1);
    await expect(row).toHaveAttribute("data-unknown", /Divers$/);
    await row.click();
    await gu.pick("Super Nintendo");
    await expect(gu.view.locator(".set-item[data-unknown]")).toHaveCount(0, { timeout: 15_000 });
    await expect(gu.view.getByText("Tout a été reconnu")).toBeVisible();

    // Remembered in the settings, by folder name.
    const fixes = (gu.settings().library as { folderSystems: Record<string, string> }).folderSystems;
    expect(Object.values(fixes)).toContain("snes");

    // And the game is in the console after the re-import.
    await expect
      .poll(
        async () => (await snesGames(gu)).some((g) => g.name.includes("Mystery Quest")),
        { timeout: 15_000 },
      )
      .toBe(true);
  });
});

test.describe("import from another frontend", () => {
  const SNES_GAME = "Pegasus Quest.zip";
  test.use({
    roms: {
      [`snes/${SNES_GAME}`]: "test rom Pegasus Quest",
      // Pegasus metadata next to the games: one game of the library, one elsewhere.
      "snes/metadata.pegasus.txt": [
        "collection: Super Nintendo",
        "shortname: snes",
        "",
        "game: Pegasus Quest",
        `file: ${SNES_GAME}`,
        "developer: Studio Pégase",
        "description: Une description venue de Pegasus.",
        "",
        "game: Far Away",
        "file: D:/Ailleurs/Far Away.zip",
        "description: Not in the library.",
        "",
      ].join("\n"),
    },
  });

  test("Pegasus metadata is found, previewed, then merged into the game", async ({ gu }) => {
    await openLibrarySettings(gu);
    await item(gu, "importFrontend").click();
    const row = gu.view.locator(".set-item[data-frontend^='pegasus:']");
    await expect(row).toHaveCount(1, { timeout: 15_000 });
    await expect(row).toContainText("Pegasus");
    await expect(row).toContainText("2 jeux");

    // The preview changes nothing.
    await row.click();
    await expect(gu.view.getByText("Aperçu, rien n'a encore changé")).toBeVisible();
    await expect(gu.view.getByText("1 jeux associés")).toBeVisible();
    await expect(gu.view.getByText(/1 jeux hors de tes dossiers de jeux/)).toBeVisible();

    await gu.view.locator(".set-item[data-import]").click();
    await gu.pick("Importer");
    await expect(gu.view.getByText("Résultat de l'import")).toBeVisible({ timeout: 15_000 });

    // The description is now the game's.
    await expect
      .poll(() => snesDescription(gu, "Pegasus Quest"), { timeout: 15_000 })
      .toContain("Une description venue de Pegasus.");
  });
});
