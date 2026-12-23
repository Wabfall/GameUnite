// The interface in each of its languages, on the real app: what the language setting, the setup's
// language choice and Windows' own language give on screen. No raw key (`tabs.home`), no
// placeholder left (`{name}`) and no French left in the chrome of a non-French interface.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { LANGUAGES, type Language } from "../../ui/src/lib/i18n/languages";
import { expect, test, type Gu } from "../app";

type Dict = Record<string, string>;
const I18N = join(__dirname, "..", "..", "ui", "src", "lib", "i18n");
const dict = (id: string): Dict => JSON.parse(readFileSync(join(I18N, `${id}.json`), "utf8"));
const EN = dict("en");
const FR = dict("fr");
/** Keys as they would show if `t()` did not find them (dotted: `tabs.home`). */
const KEYS = Object.keys(EN).filter((k) => k.includes("."));
const TABS = ["home", "systems", "collections", "favorites", "search"];

/** Texts on screen that are a raw key or keep a `{placeholder}`, plus French texts in the chrome. */
async function leaks(gu: Gu, l: Language): Promise<string[]> {
  const d = dict(l.id);
  const own = new Set([...Object.values(d), ...Object.values(EN)]);
  // French only: a French text no other key of this language or of English has.
  const french =
    l.id === "fr" ? [] : Object.values(FR).filter((v) => /\p{L}{4,}/u.test(v) && !/\{/.test(v) && !own.has(v));
  return gu.page.evaluate(
    ([keys, french]) => {
      const raw = new Set(keys);
      const fr = new Set(french);
      const out: string[] = [];
      const bad = (s: string) => raw.has(s) || /\{[a-z]\w*\}/i.test(s);
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const el = n.parentElement;
        if (!el || el.closest("script, style, [hidden]")) continue;
        const s = (n.textContent ?? "").trim();
        if (!s) continue;
        if (bad(s)) out.push(s);
        // The chrome only: game data (names, genres, descriptions) is French in the test library.
        else if (fr.has(s) && el.closest(".top, .hints, .set-sec, .set-group")) out.push(`fr: ${s}`);
      }
      for (const el of Array.from(document.querySelectorAll("[aria-label], [title], [placeholder]")))
        for (const a of ["aria-label", "title", "placeholder"]) {
          const v = el.getAttribute(a)?.trim();
          if (v && bad(v)) out.push(`${a}=${v}`);
        }
      return out;
    },
    [KEYS, french] as const,
  );
}

async function expectClean(gu: Gu, l: Language, where: string): Promise<void> {
  // Let the view settle (lists, async labels) before reading it.
  await gu.page.waitForTimeout(300);
  expect(await leaks(gu, l), `${l.id}, ${where}`).toEqual([]);
}

test.describe("every language", () => {
  test.describe.configure({ timeout: 120_000 });

  for (const l of LANGUAGES) {
    test.describe(l.id, () => {
      test.use({ settings: { language: l.id } });

      test(`${l.name}: tabs, pages and every settings section`, async ({ gu }) => {
        const d = dict(l.id);
        await expect(gu.page.locator("html")).toHaveAttribute("lang", l.locale);
        for (const tab of TABS) await expect(gu.page.locator(`.top [data-tab="${tab}"]`)).toHaveText(d[`tabs.${tab}`]);
        await expectClean(gu, l, "home");

        for (const tab of ["systems", "collections", "favorites"]) {
          await gu.tab(tab);
          await expectClean(gu, l, tab);
        }

        // A console, then a game's page.
        await gu.tab("systems");
        await gu.view.locator('.fx[data-sys="snes"]').click();
        await expectClean(gu, l, "console snes");
        await gu.view.locator('.grid .fx[data-name="ActRaiser"]').click();
        await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
        await expectClean(gu, l, "game page");

        // Settings: the first group's title, then each section.
        await gu.tab("home");
        await gu.page.locator('.top [data-act="settings"]').click();
        await expect(gu.view.locator(".settings")).toBeVisible();
        await expect(gu.view.locator(".set-group").first()).toHaveText(d["settings.group.games"]);
        const sections = await gu.view
          .locator(".set-sec")
          .evaluateAll((els) => els.map((e) => e.getAttribute("data-sec") ?? ""));
        expect(sections.length).toBeGreaterThan(5);
        for (const sec of sections) {
          await gu.view.locator(`.set-sec[data-sec="${sec}"]`).click();
          await expect(gu.view.locator(`.set-sec[data-sec="${sec}"]`)).toHaveClass(/\bon\b/);
          await expectClean(gu, l, `settings ${sec}`);
        }
      });
    });
  }
});

test.describe("language setting", () => {
  test("Settings list the system language and the 14 languages; Deutsch reloads in German", async ({ gu }) => {
    const de = dict("de");
    // The machine's language (French on Wabfall's PC, English on CI), English when unknown. Read
    // now: later the page reloads with each language change, and an evaluate during a reload fails.
    const system = await gu.page.evaluate(() => navigator.language.toLowerCase());
    await gu.page.locator('.top [data-act="settings"]').click();
    await gu.view.locator('.set-sec[data-sec="interface"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="language"]').first().click();
    await expect(gu.modal.locator("button.opt")).toContainText([
      FR["set.language.system"],
      ...LANGUAGES.map((l) => l.name),
    ]);

    await gu.pick("Deutsch");
    await expect(gu.page.locator('.top [data-tab="home"]')).toHaveText(de["tabs.home"], { timeout: 15_000 });
    await expect(gu.page.locator("html")).toHaveAttribute("lang", "de-DE");
    expect(gu.settings().language).toBe("de");

    // The settings are open again, on the same section, with the focus on it.
    await expect(gu.view.locator('.set-sec[data-sec="interface"]')).toHaveClass(/\bon\b/);
    await expect(gu.view.locator('.set-sec[data-sec="interface"]')).toHaveClass(/\bf\b/);

    // Back to the system's language: the setting is cleared.
    await gu.view.locator('.set-panel .set-item[data-item="language"]').first().click();
    await gu.pick(de["set.language.system"]);
    await expect.poll(() => gu.settings().language ?? null, { timeout: 15_000 }).toBeNull();
    const expected =
      LANGUAGES.find((l) => l.id === system) ?? LANGUAGES.find((l) => l.id === system.split(/[-_]/)[0]) ?? LANGUAGES[0];
    await expect(gu.page.locator("html")).toHaveAttribute("lang", expected.locale, { timeout: 15_000 });
    await expect(gu.page.locator('.top [data-tab="home"]')).toHaveText(dict(expected.id)["tabs.home"]);
  });
});

test.describe("system language", () => {
  // No setting: the language WebView2 gets from Windows, here forced to Polish.
  test.use({ settings: { language: null }, browserArgs: ["--lang=pl"] });

  test("without a setting, the interface follows Windows' language", async ({ gu }) => {
    const pl = dict("pl");
    expect(await gu.page.evaluate(() => navigator.language), "WebView2 did not take --lang=pl").toMatch(/^pl\b/);
    await expect(gu.page.locator("html")).toHaveAttribute("lang", "pl-PL");
    await expect(gu.page.locator('.top [data-tab="home"]')).toHaveText(pl["tabs.home"]);
    // A page full of counts: Polish plural forms, nothing left untranslated.
    await gu.tab("systems");
    await expectClean(
      gu,
      LANGUAGES.find((l) => l.id === "pl")!,
      "systems",
    );
  });
});

test.describe("setup in another language", () => {
  test.use({ fresh: true });
  test.describe.configure({ timeout: 120_000 });

  test("Welcome lists 14 languages; 日本語 reloads the setup in Japanese, every screen translated", async ({ gu }) => {
    const ja = dict("ja");
    const japanese = LANGUAGES.find((l) => l.id === "ja")!;
    const title = gu.view.locator(".setup-intro h1");
    await expect(title).toHaveText(FR["setup.screen.welcome.title"], { timeout: 20_000 });

    await gu.view.locator("[data-setup-language]").click();
    await expect(gu.modal.locator("button.opt")).toContainText([
      FR["setup.welcome.system"].replace("{name}", "Français"),
      ...LANGUAGES.map((l) => l.name),
    ]);
    await gu.pick("日本語");

    // The interface reloads, back on the welcome screen, now in Japanese.
    await expect(title).toHaveText(ja["setup.screen.welcome.title"], { timeout: 20_000 });
    await expect(gu.view.locator("[data-setup-language] small")).toHaveText("日本語");
    expect(gu.settings().language).toBe("ja");

    // Every screen of the setup, with A, until the summary.
    const summary = gu.view.locator('[data-screen="summary"]');
    for (let i = 0; i < 200 && (await summary.count()) === 0; i++) {
      await expectClean(gu, japanese, `setup screen ${(await title.textContent()) ?? "?"}`);
      await gu.nav("accept");
      await expect(gu.view.locator("[data-setup-next]:not([disabled])")).toHaveCount(1, { timeout: 60_000 });
    }
    await expect(summary).toBeVisible();
    await expectClean(gu, japanese, "setup summary");
  });
});

// A Steam download in German: the status line's words, units and number format.
const OWNED = JSON.stringify({
  response: { game_count: 1, games: [{ appid: 1145360, name: "Hades", playtime_forever: 0, rtime_last_played: 0 }] },
});
const MIDDLE = `"AppState"
{
	"appid"		"1145360"
	"name"		"Hades"
	"StateFlags"		"1042"
	"installdir"		"Hades"
	"BytesToDownload"		"7200000000"
	"BytesDownloaded"		"4500000000"
	"BytesToStage"		"7200000000"
	"BytesStaged"		"7200000000"
}
`;

test.describe("downloads in German", () => {
  test.use({
    settings: {
      language: "de",
      pcGames: {
        steam: true,
        epic: false,
        ubisoft: false,
        gog: false,
        ea: false,
        battlenet: false,
        xbox: false,
        riot: false,
        ankama: false,
        minecraft: false,
        amazon: false,
        itch: false,
        rockstar: false,
        hoyoverse: false,
        wargaming: false,
        roblox: false,
        lutris: false,
        launchers: false,
        local: false,
        showOwned: true,
      },
    },
    files: { "cache/stores/steam-owned.json": OWNED, "steam/steamapps/common/Hades/.keep": "" },
    env: { GU_TEST_NO_OPEN: "1" },
  });

  test("the install panel speaks German, with German numbers", async ({ gu }) => {
    const de = dict("de");
    const fs = await import("node:fs");
    const path = await import("node:path");
    const manifestPath = path.join(gu.fx.data, "steam", "steamapps", "appmanifest_1145360.acf");

    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="pcgames"]').click();
    await gu.view.locator('.grid .fx[data-name="Hades"]').click();
    const install = gu.page.locator('[data-act="install"]');
    await expect(install).toContainText(de["store.install"].replace("{store}", "Steam"));
    await install.click();
    const panel = gu.page.locator(".install-panel.downloading");
    await expect(panel).toContainText(de["download.status.confirm_steam"], { timeout: 15_000 });

    fs.mkdirSync(path.dirname(manifestPath), { recursive: true });
    fs.writeFileSync(manifestPath, MIDDLE);
    // 4.5 of the 7.2 GB to download, German decimal comma.
    await expect(panel).toContainText(`4,5 / 7,2 ${de["unit.gb"]}`, { timeout: 15_000 });
    await expectClean(
      gu,
      LANGUAGES.find((l) => l.id === "de")!,
      "install panel",
    );
  });
});
