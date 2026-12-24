import { describe, expect, it } from "vitest";
import { densityScale, displayVars } from "./display";

describe("display", () => {
  it("density: automatic by height, or chosen", () => {
    expect(densityScale("auto", 700)).toBe(0.9);
    expect(densityScale("auto", 1440)).toBe(1);
    expect(densityScale("large", 700)).toBe(1.15);
    expect(densityScale("compact", 2160)).toBe(0.9);
  });

  it("text scale and safe margins", () => {
    expect(displayVars({ theme: "salon", density: "normal", textScale: 115, overscan: 3 }, 1920, 1080)).toEqual({
      "--k": "1",
      "--k-page": "1",
      "--fs": "1.15",
      "--os-x": "58px",
      "--os-y": "32px",
    });
    expect(displayVars({ theme: "salon", density: "auto", textScale: 100, overscan: 9 }, 1000, 1000)["--os-x"]).toBe(
      "50px",
    );
  });

  it("phones and tablets keep their sizes until the player chooses a density", () => {
    const at = (density: "auto" | "large") =>
      displayVars({ theme: "salon", density, textScale: 100, overscan: 0 }, 1280, 800)["--k-page"];
    expect(at("auto")).toBe("1");
    expect(at("large")).toBe("1.15");
  });
});
