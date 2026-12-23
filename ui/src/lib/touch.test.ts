import { expect, it } from "vitest";
import type { Action } from "./glyphs";
import { firstShown, isKeyboardKey, isTouchOnly, navForAction, touchHints } from "./touch";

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
  // A pad plugged in: its buttons are shown until the screen is touched, then at its next press.
  expect(isTouchOnly({ coarse: true, pad: true, lastInput: null })).toBe(false);
  expect(isTouchOnly({ coarse: true, pad: true, lastInput: "touch" })).toBe(true);
  expect(isTouchOnly({ coarse: true, pad: true, lastInput: "pad" })).toBe(false);
  // The pad is unplugged: back to the fingers on a phone, to the mouse on a PC.
  expect(isTouchOnly({ coarse: true, pad: false, lastInput: "pad" })).toBe(true);
  expect(isTouchOnly({ coarse: false, pad: false, lastInput: "pad" })).toBe(false);
});

it("the first press of a pad starts from what is on screen", () => {
  const box = (top: number, left = 0) => ({ top, bottom: top + 100, left, right: left + 100 });
  const free = { top: 60, bottom: 340, left: 0, right: 800 };
  // The row scrolled under the bar is passed over, the first whole one is taken.
  expect(
    firstShown(
      [
        { item: "gone", box: box(-300) },
        { item: "cut", box: box(20) },
        { item: "whole", box: box(140) },
      ],
      free,
    ),
  ).toBe("whole");
  // A lane slid sideways: its first whole cover.
  expect(
    firstShown(
      [
        { item: "cut", box: box(140, -40) },
        { item: "whole", box: box(140, 80) },
      ],
      free,
    ),
  ).toBe("whole");
  // Nothing whole: what shows a little; nothing at all: null.
  expect(firstShown([{ item: "cut", box: box(300) }], free)).toBe("cut");
  expect(firstShown([{ item: "gone", box: box(900) }], free)).toBeNull();
});

it("the phone's own keys (back gesture, volume) do not mean a keyboard", () => {
  for (const k of ["Escape", "GoBack", "BrowserBack", "Unidentified", "AudioVolumeUp", "MediaPlayPause"]) {
    expect(isKeyboardKey(k), k).toBe(false);
  }
  for (const k of ["ArrowDown", "Enter", "a", "Tab", "F2"]) expect(isKeyboardKey(k), k).toBe(true);
});

it("by touch, only a screen's own hints stay as buttons", () => {
  const all: [Action, string][] = [
    ["accept", "Open"],
    ["back", "Back"],
    ["favorite", "Favourite"],
    ["menu", "Options"],
    ["select", "Surprise me"],
    ["tabs", "Tabs"],
    ["sound", "Reset"],
  ];
  // A list or the home screen: a tap, Back, the bottom tabs and ⋮ do it all.
  expect(touchHints(all, { setup: false, special: false, own: [] })).toEqual([]);
  // A screen's own command on a button stays (not Do it on A: a tap does it).
  expect(touchHints(all, { setup: false, special: false, own: ["accept", "sound"] })).toEqual([["sound", "Reset"]]);
  // Editor, manual, scraper: their commands stay, without Open and Back.
  expect(touchHints(all, { setup: false, special: true, own: [] }).map(([a]) => a)).toEqual([
    "favorite",
    "menu",
    "select",
    "tabs",
    "sound",
  ]);
  // The setup keeps what it asked for (Back and Next).
  expect(touchHints(all, { setup: true, special: false, own: [] })).toBe(all);
});
