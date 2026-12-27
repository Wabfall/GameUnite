import { beforeAll, describe, expect, it, vi } from "vitest";
import { FocusEngine } from "./engine";

function rect(e: Element, left: number, top: number, w: number, h: number) {
  e.getBoundingClientRect = () =>
    ({ left, top, right: left + w, bottom: top + h, width: w, height: h, x: left, y: top, toJSON() {} }) as DOMRect;
}

beforeAll(() => {
  Element.prototype.getClientRects = function () {
    return [{}] as unknown as DOMRectList;
  };
  Element.prototype.scrollTo = function () {} as typeof Element.prototype.scrollTo;
});

function setup() {
  document.body.innerHTML = "";
  const view = document.createElement("section");
  view.className = "view";
  document.body.appendChild(view);
  const tiles = [0, 1].map((r) => {
    const row = document.createElement("section");
    row.className = "row";
    const lane = document.createElement("div");
    lane.className = "lane";
    rect(lane, 0, r * 300, 2000, 250);
    row.appendChild(lane);
    view.appendChild(row);
    return [0, 1, 2].map((c) => {
      const b = document.createElement("button");
      b.className = "fx tile";
      rect(b, c * 200, r * 300, 180, 250);
      lane.appendChild(b);
      return b;
    });
  });
  const focused: HTMLElement[] = [];
  const engine = new FocusEngine({ roots: () => [view], onFocus: (e) => focused.push(e) });
  return { view, tiles, engine, focused };
}

describe("FocusEngine", () => {
  it("moves and marks the focus", () => {
    const { tiles, engine, focused } = setup();
    engine.set(tiles[0][0]);
    engine.move("right");
    expect(engine.cur).toBe(tiles[0][1]);
    expect(tiles[0][1].classList.contains("f")).toBe(true);
    expect(tiles[0][0].classList.contains("f")).toBe(false);
    engine.move("down");
    expect(engine.cur).toBe(tiles[1][1]);
    expect(focused).toEqual([tiles[0][0], tiles[0][1], tiles[1][1]]);
  });

  it("a second press while the rows still slide goes where they will be", () => {
    const { view, tiles, engine } = setup();
    // Up just went back to the first row: it still slides down from above, and the button of the
    // game shown at the top, which does not move, is under it for now.
    const track = document.createElement("div");
    track.className = "track";
    track.append(...view.querySelectorAll(".row"));
    const fav = document.createElement("button");
    fav.className = "fx";
    rect(fav, 0, 40, 180, 50);
    view.append(track, fav);
    [0, 1].forEach((r) => tiles[r].forEach((b, c) => rect(b, c * 200, r * 300 - 200, 180, 250)));
    track.style.transform = "translateY(0px)";
    const style = vi.spyOn(window, "getComputedStyle").mockReturnValue({
      transform: "matrix(1, 0, 0, 1, 0, -300)",
      paddingLeft: "0px",
    } as CSSStyleDeclaration);
    engine.set(tiles[0][0]);
    engine.move("down");
    expect(engine.cur).toBe(tiles[1][0]);
    style.mockRestore();
  });

  it("the system's focus goes with the selection, not with the mouse", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][0]);
    expect(document.activeElement).toBe(tiles[0][0]);
    engine.move("right");
    expect(document.activeElement).toBe(tiles[0][1]);
    engine.set(tiles[1][2], true);
    expect(engine.cur).toBe(tiles[1][2]);
    expect(document.activeElement).toBe(tiles[0][1]);
    engine.restore();
    expect(document.activeElement).toBe(tiles[1][2]);
  });

  it("a field being typed in keeps the system's focus until a move", () => {
    const { view, tiles, engine } = setup();
    const field = document.createElement("input");
    view.prepend(field);
    field.focus();
    engine.focusFirst();
    expect(engine.cur).toBe(tiles[0][0]);
    expect(document.activeElement).toBe(field);
    engine.move("right");
    expect(document.activeElement).toBe(tiles[0][1]);
  });

  it("right at the end of a short row does not jump to the longer row below", () => {
    const { tiles, engine } = setup();
    tiles[0][2].remove();
    engine.set(tiles[0][1]);
    engine.move("right");
    expect(engine.cur).toBe(tiles[0][1]);
  });

  it("drop forgets the focus and its mark", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][0]);
    engine.drop();
    engine.set(tiles[1][1]);
    expect(document.querySelectorAll(".f")).toHaveLength(1);
  });

  it("stays put at an edge", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][0]);
    engine.move("left");
    engine.move("up");
    expect(engine.cur).toBe(tiles[0][0]);
  });

  it("comes back to the tile left in a lane", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[0][2]);
    engine.move("down");
    engine.move("left");
    engine.move("left");
    expect(engine.cur).toBe(tiles[1][0]);
    engine.move("up");
    expect(engine.cur).toBe(tiles[0][2]);
  });

  it("up from the rows reaches Play, not the button beside it that is nearer", () => {
    const { view, tiles, engine } = setup();
    const acts = document.createElement("div");
    acts.className = "nact";
    const [play, heart] = [0, 420].map((left) => {
      const b = document.createElement("button");
      b.className = "fx btn";
      rect(b, left, -80, 100, 44);
      acts.appendChild(b);
      return b;
    });
    view.appendChild(acts);
    engine.set(tiles[0][2]);
    engine.move("up");
    expect(engine.cur).toBe(play);
    engine.move("right");
    expect(engine.cur).toBe(heart);
    engine.move("down");
    expect(engine.cur).toBe(tiles[0][2]);
  });

  it("restores the view memory and clicks on activate", () => {
    const { tiles, engine } = setup();
    engine.set(tiles[1][2]);
    engine.set(tiles[0][0]);
    engine.set(tiles[1][2]);
    engine.cur = null;
    engine.focusFirst();
    expect(engine.cur).toBe(tiles[1][2]);
    const click = vi.fn();
    tiles[1][2].addEventListener("click", click);
    engine.activate();
    expect(click).toHaveBeenCalledOnce();
  });

  it("focuses the first element when nothing has the focus", () => {
    const { tiles, engine } = setup();
    engine.move("right");
    expect(engine.cur).toBe(tiles[0][0]);
  });
});
