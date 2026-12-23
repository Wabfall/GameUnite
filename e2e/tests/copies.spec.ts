// One entry per game (decision D50): its copies share it, and the page says which one plays.
import { expect, test, type Gu } from "../app";

type Copy = { id: number; label: string };
type Detail = { summary: { favorite: boolean }; copies: Copy[] };

/** The game's page, from the console's list. */
async function openPage(gu: Gu): Promise<number> {
  const tile = gu.view.locator('[data-name="Aerobiz Test"]');
  await gu.tab("systems");
  await gu.view.locator('[data-sys="snes"]').first().click();
  await expect(tile).toHaveCount(1);
  await tile.click();
  await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
  return Number(await gu.view.locator("[data-gpage]").getAttribute("data-g"));
}

test.describe("two regions of one game", () => {
  test.use({ roms: { "snes/Aerobiz Test (Europe).zip": "europe", "snes/Aerobiz Test (USA).zip": "usa" } });

  test("are one game in the lists, and its page starts the copy chosen", async ({ gu }) => {
    await openPage(gu);
    const from = gu.view.locator('[data-act="from"]');
    await expect(from).toContainText("Europe");
    // With a pad, X opens the choice.
    await gu.plugPad();
    await expect(gu.page.locator('.hints [data-hint="sound"]')).toContainText("D'où jouer");
    await gu.nav("sound");
    await expect(gu.modal.locator("button.opt")).toHaveCount(2);
    await gu.nav("down", "accept");
    await expect(gu.modal).toHaveCount(0);
    await expect(from).toContainText("USA");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);

    await gu.view.locator('[data-act="play"]').click();
    await expect.poll(() => gu.log()).toContain("game started: Aerobiz Test (USA)");
  });

  test("share the favourite, and the choice stays after going back", async ({ gu }) => {
    const id = await openPage(gu);
    const { copies } = await gu.invoke<Detail>("game", { id });
    expect(copies.map((c) => c.label)).toEqual(["Europe", "USA"]);
    const usa = copies[1].id;
    await gu.view.locator('[data-act="from"]').click();
    await gu.modal.locator("button.opt", { hasText: "USA" }).click();
    await expect(gu.view.locator('[data-act="from"]')).toContainText("USA");
    await gu.nav("favorite");
    await expect.poll(async () => (await gu.invoke<Detail>("game", { id: usa })).summary.favorite).toBe(true);
    expect((await gu.invoke<Detail>("game", { id: copies[0].id })).summary.favorite).toBe(true);
    await gu.nav("back");
    expect(await openPage(gu)).toBe(usa);
    await expect(gu.view.locator('[data-act="from"]')).toContainText("USA");
  });
});

test("a game with one copy has nothing to choose", async ({ gu }) => {
  await gu.nav("accept");
  await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
  await expect(gu.view.locator('[data-act="play"], [data-act="continue"]').first()).toBeVisible();
  await expect(gu.view.locator('[data-act="from"]')).toHaveCount(0);
});
