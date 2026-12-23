import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { sheet } from "./sheet";

let wrap: HTMLElement;
let panel: HTMLElement;
let close: () => void;
const touch = (type: string, y: number, target: Element = panel) =>
  target.dispatchEvent(
    Object.assign(new Event(type, { bubbles: true, cancelable: true }), { touches: [{ clientY: y }] }),
  );

beforeEach(() => {
  document.body.innerHTML = '<div id="w"><div class="panel"><h2>T</h2></div></div>';
  wrap = document.querySelector("#w")!;
  panel = document.querySelector(".panel")!;
  panel.getBoundingClientRect = () => ({ top: 400 }) as DOMRect;
  close = vi.fn();
});
afterEach(() => (document.body.innerHTML = ""));

it("follows the finger, closes once pulled far enough, else comes back", () => {
  sheet(wrap, { on: () => true, close });
  touch("touchstart", 420);
  touch("touchmove", 470);
  expect(panel.style.transform).toBe("translateY(50px)");
  touch("touchend", 470);
  expect(close).not.toHaveBeenCalled();
  expect(panel.style.transform).toBe("");

  touch("touchstart", 420);
  touch("touchmove", 380); // never above its place
  expect(panel.style.transform).toBe("translateY(0px)");
  touch("touchmove", 540);
  touch("touchend", 540);
  expect(close).toHaveBeenCalledOnce();
});

it("a finger lower in the list scrolls it, and a side panel stays", () => {
  let bottom = true;
  sheet(wrap, { on: () => bottom, close });
  touch("touchstart", 600);
  touch("touchmove", 760);
  touch("touchend", 760);
  bottom = false;
  touch("touchstart", 420);
  touch("touchmove", 600);
  touch("touchend", 600);
  expect(panel.style.transform).toBe("");
  expect(close).not.toHaveBeenCalled();
});
