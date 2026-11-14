import { expect, test, type Gu } from "../app";

async function resize(gu: Gu, width: number, height: number, format: string): Promise<void> {
  await gu.page.setViewportSize({ width, height });
  await expect(gu.page.locator("html")).toHaveAttribute("data-format", format);
}

const px = (gu: Gu, sel: string, prop: string) =>
  gu.page.locator(sel).first().evaluate((el, p) => parseFloat(getComputedStyle(el).getPropertyValue(p)), prop);

test.describe("landscape formats", () => {
  test("pocket (phone sideways): small tabs and covers", async ({ gu }) => {
    await resize(gu, 832, 384, "pocket");
    expect(await px(gu, ".top .tab", "font-size")).toBeLessThanOrEqual(12.5);
    expect(await px(gu, ".lane .poster", "width")).toBeLessThanOrEqual(76);
  });

  test("medium (handheld): between pocket and salon", async ({ gu }) => {
    await resize(gu, 960, 540, "medium");
    const tab = await px(gu, ".top .tab", "font-size");
    expect(tab).toBeGreaterThan(12.5);
    expect(tab).toBeLessThan(15);
  });

  test("salon is unchanged at 1600 × 900", async ({ gu }) => {
    await expect(gu.page.locator("html")).toHaveAttribute("data-format", "salon");
    expect(await px(gu, ".top .tab", "font-size")).toBe(15);
  });
});
