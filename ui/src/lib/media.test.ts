import { describe, expect, it } from "vitest";
import { art, bumpMedia, has, mediaBaseFor, mediaUrl } from "./media";

describe("media", () => {
  it("uses http://gu.localhost on Windows and Android, gu:// elsewhere", () => {
    const android =
      "Mozilla/5.0 (Linux; Android 17; SM-S928B Build/BP2A; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/142.0 Mobile Safari/537.36";
    expect(mediaBaseFor(android)).toBe("http://gu.localhost/");
    expect(mediaBaseFor("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/142.0")).toBe("http://gu.localhost/");
    expect(mediaBaseFor("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15")).toBe(
      "gu://localhost/",
    );
    expect(mediaBaseFor("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15")).toBe("gu://localhost/");
  });

  it("builds protocol URLs", () => {
    expect(mediaUrl(12, "cover", "poster")).toBe("gu://localhost/12/cover?s=poster");
    expect(mediaUrl(12, "video")).toBe("gu://localhost/12/video");
    expect(mediaUrl(3, "art", "backdrop")).toBe("gu://localhost/3/art?s=backdrop");
  });

  it("prefers an illustration and softens a lone cover", () => {
    expect(art({ id: 1, media: ["cover", "screenshot"] }, "wide")).toEqual({
      url: "gu://localhost/1/art?s=wide",
      soft: false,
    });
    expect(art({ id: 2, media: ["cover"] }, "backdrop")).toEqual({
      url: "gu://localhost/2/cover?s=backdrop",
      soft: true,
    });
    expect(art({ id: 3, media: [] }, "wide")).toBeNull();
    expect(has({ id: 1, media: ["video"] }, "video")).toBe(true);
  });

  it("changes the URL of a game whose images changed", () => {
    expect(mediaUrl(9, "cover", "poster")).not.toContain("v=");
    bumpMedia(9);
    expect(mediaUrl(9, "cover", "poster")).toMatch(/\/9\/cover\?s=poster&v=1$/);
    expect(mediaUrl(9, "manual")).toMatch(/\/9\/manual\?v=1$/);
  });
});
