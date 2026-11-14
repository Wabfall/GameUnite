import { expect, it } from "vitest";
import { isKeyboardKey, isTouchOnly, navForAction } from "./touch";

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

it("touch: the last input decides, the primary pointer before any input", () => {
  // A phone before any input (its primary pointer is coarse, even with a stylus around).
  expect(isTouchOnly({ coarse: true, pad: false, lastInput: null })).toBe(true);
  // A PC before any input.
  expect(isTouchOnly({ coarse: false, pad: false, lastInput: null })).toBe(false);
  // A finger or a stylus (S Pen) on a PC with a touch screen.
  expect(isTouchOnly({ coarse: false, pad: false, lastInput: "touch" })).toBe(true);
  // A mouse or a key on a phone or tablet.
  expect(isTouchOnly({ coarse: true, pad: false, lastInput: "mouse" })).toBe(false);
  expect(isTouchOnly({ coarse: true, pad: false, lastInput: "key" })).toBe(false);
  // A pad plugged in: its buttons are shown.
  expect(isTouchOnly({ coarse: true, pad: true, lastInput: "touch" })).toBe(false);
});

it("the phone's own keys (back gesture, volume) do not mean a keyboard", () => {
  for (const k of ["Escape", "GoBack", "BrowserBack", "Unidentified", "AudioVolumeUp", "MediaPlayPause"]) {
    expect(isKeyboardKey(k), k).toBe(false);
  }
  for (const k of ["ArrowDown", "Enter", "a", "Tab", "F2"]) expect(isKeyboardKey(k), k).toBe(true);
});
