import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { doneText, phonePage } from "./phonelogin";

describe("sign-in from a phone", () => {
  beforeEach(() => setLanguage("fr"));

  it("Steam: the key, and the profile only when no Steam client is signed in", () => {
    const page = phonePage("steam");
    expect(page.lang).toBe("fr-FR");
    expect(page.fields.map((f) => [f.name, f.secret, f.optional])).toEqual([
      ["key", true, false],
      ["account", false, true],
    ]);
    expect(page.links[0].url).toBe("https://steamcommunity.com/dev/apikey");
    expect(phonePage("steam", true).fields.find((f) => f.name === "account")?.optional).toBe(false);
  });

  it("RetroAchievements: user, key and password, the two last as dots", () => {
    const page = phonePage("cheevos");
    expect(page.fields.map((f) => [f.name, f.secret, f.optional])).toEqual([
      ["user", false, false],
      ["key", true, false],
      ["password", true, false],
    ]);
    expect(page.submit).toBe("Envoyer à GameUnite");
  });

  it("says what was done", () => {
    expect(doneText("steam", 42)).toContain("42");
    expect(doneText("cheevos")).toBe("Connecté à RetroAchievements");
  });
});
