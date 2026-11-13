import { describe, expect, it } from "vitest";
import { layoutFor } from "./index";
import Rows from "./Rows.svelte";

describe("layouts", () => {
  it("rows, and rows for anything unknown", () => {
    expect(layoutFor("rows")).toBe(Rows);
    expect(layoutFor(undefined)).toBe(Rows);
    expect(layoutFor("xmb")).toBe(Rows);
  });
});
