import { expect, it } from "vitest";
import { isTouchOnly, navForAction } from "./touch";

it("a tapped hint sends the command its button would", () => {
  expect(navForAction("accept")).toBe("accept");
  expect(navForAction("back")).toBe("back");
  expect(navForAction("favorite")).toBe("favorite");
  expect(navForAction("sound")).toBe("sound");
  expect(navForAction("menu")).toBe("menu");
  expect(navForAction("select")).toBe("select");
  // Pairs (LB / RB, LT / RT): a tap goes forward.
  expect(navForAction("tabs")).toBe("tab_next");
  expect(navForAction("letters")).toBe("page_next");
});

it("touch only: a coarse pointer, no fine one, no pad and no key pressed yet", () => {
  const env = { coarse: true, fine: false, pad: false, keyUsed: false };
  expect(isTouchOnly(env)).toBe(true);
  expect(isTouchOnly({ ...env, pad: true })).toBe(false);
  expect(isTouchOnly({ ...env, keyUsed: true })).toBe(false);
  expect(isTouchOnly({ ...env, fine: true })).toBe(false);
  expect(isTouchOnly({ ...env, coarse: false })).toBe(false);
});
