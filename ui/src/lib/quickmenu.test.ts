import { describe, expect, it } from "vitest";
import { qualityEntries } from "./quickmenu";

describe("quality entries", () => {
  it("shows 60 fps only when a patch exists", () => {
    const e = qualityEntries({ bias: 0, widescreen: null, fps60: false }, { widescreen: true, fps60: false });
    expect(e.map((x) => x.id)).toEqual(["quality", "widescreen"]);
    const f = qualityEntries({ bias: 1, widescreen: null, fps60: true }, { widescreen: false, fps60: true });
    expect(f.map((x) => x.id)).toEqual(["quality", "fps60"]);
    expect(f[0].value).toBe("Plus beau");
  });
});
