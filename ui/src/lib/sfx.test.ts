import { afterEach, describe, expect, it, vi } from "vitest";
import { sfx, themeSoundUrls } from "./sfx";

class FakeCtx {
  state = "running";
  currentTime = 0;
  destination = {};
  started: string[] = [];
  createDynamicsCompressor() {
    return { threshold: { value: 0 }, ratio: { value: 0 }, connect: (n: unknown) => n };
  }
  createGain() {
    const ramp = () => {};
    return { gain: { value: 0, setValueAtTime: ramp, exponentialRampToValueAtTime: ramp }, connect: (n: unknown) => n };
  }
  createOscillator() {
    const ramp = () => {};
    return {
      type: "",
      frequency: { setValueAtTime: ramp, exponentialRampToValueAtTime: ramp },
      connect: (n: unknown) => n,
      start: () => this.started.push("osc"),
      stop: () => {},
    };
  }
  createBufferSource() {
    return { buffer: null as unknown, connect: (n: unknown) => n, start: () => this.started.push("file") };
  }
  async decodeAudioData(b: ArrayBuffer) {
    if (b.byteLength === 0) throw new Error("bad audio");
    return { duration: 0.1 };
  }
  resume() {
    return Promise.resolve();
  }
}

describe("theme sounds", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("keeps only known sound keys", () => {
    expect(themeSoundUrls({ move: "clic.ogg", boom: "x.ogg" }, "http://gu.localhost/")).toEqual({
      move: "http://gu.localhost/theme/clic.ogg",
    });
  });

  it("plays the theme's file, and the synthesised sound when it failed", async () => {
    vi.stubGlobal("AudioContext", FakeCtx);
    const fetcher = async (url: string) =>
      new Response(url.endsWith("ok.ogg") ? new Uint8Array([1, 2]) : new Uint8Array());
    await sfx.setThemeSounds({ move: "http://x/ok.ogg", accept: "http://x/bad.ogg" }, fetcher);
    const ctx = (sfx as unknown as { ctx: FakeCtx }).ctx;
    sfx.play("move");
    sfx.play("accept");
    expect(ctx.started).toEqual(["file", "osc", "osc"]);
    await sfx.setThemeSounds({}, fetcher);
    ctx.started = [];
    await new Promise((r) => setTimeout(r, 60));
    sfx.play("move");
    expect(ctx.started).toEqual(["osc"]);
  });
});
