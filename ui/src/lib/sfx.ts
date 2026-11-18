/** Interface sounds, console style: short, soft, synthesised with Web Audio (no files). */
import { themeFile } from "./theme";

export type Sfx = "move" | "accept" | "back" | "tab" | "bump" | "open" | "toggle" | "launch" | "error";

type Tone = {
  /** Start and end frequency (Hz). */
  f: [number, number];
  /** Start, relative to the sound (s). */
  at?: number;
  dur: number;
  gain: number;
  type?: OscillatorType;
};

/** Each sound as a few tones (and noise for the swish). Gains are before the master volume. */
const SOUNDS: Record<Sfx, { tones: Tone[]; noise?: { dur: number; gain: number; band: [number, number] } }> = {
  // A light tick, like a cursor on a console menu.
  move: { tones: [{ f: [1650, 1250], dur: 0.028, gain: 0.16, type: "sine" }] },
  // Two notes going up: confirm.
  accept: {
    tones: [
      { f: [740, 740], dur: 0.05, gain: 0.16, type: "triangle" },
      { f: [1110, 1110], at: 0.045, dur: 0.09, gain: 0.14, type: "triangle" },
    ],
  },
  // Going down: back.
  back: { tones: [{ f: [820, 470], dur: 0.09, gain: 0.15, type: "triangle" }] },
  // Air swish when the tab or section changes.
  tab: {
    tones: [{ f: [520, 700], dur: 0.06, gain: 0.05, type: "sine" }],
    noise: { dur: 0.13, gain: 0.12, band: [900, 3200] },
  },
  // Soft thud at the end of a row.
  bump: { tones: [{ f: [170, 120], dur: 0.07, gain: 0.22, type: "sine" }] },
  // A pop when a menu or dialog opens.
  open: {
    tones: [
      { f: [480, 760], dur: 0.07, gain: 0.13, type: "sine" },
      { f: [960, 960], at: 0.05, dur: 0.05, gain: 0.05, type: "sine" },
    ],
  },
  // A sparkle (favourite).
  toggle: {
    tones: [
      { f: [1320, 1320], dur: 0.05, gain: 0.1, type: "sine" },
      { f: [1760, 1760], at: 0.05, dur: 0.1, gain: 0.09, type: "sine" },
    ],
  },
  // Rising chime when a game starts.
  launch: {
    tones: [
      { f: [523, 523], dur: 0.12, gain: 0.13, type: "triangle" },
      { f: [659, 659], at: 0.08, dur: 0.12, gain: 0.13, type: "triangle" },
      { f: [784, 784], at: 0.16, dur: 0.14, gain: 0.13, type: "triangle" },
      { f: [1047, 1047], at: 0.24, dur: 0.38, gain: 0.12, type: "triangle" },
      { f: [2094, 2094], at: 0.24, dur: 0.3, gain: 0.025, type: "sine" },
    ],
  },
  // Two low notes: refused, failed.
  error: {
    tones: [
      { f: [330, 330], dur: 0.08, gain: 0.14, type: "square" },
      { f: [247, 247], at: 0.1, dur: 0.14, gain: 0.14, type: "square" },
    ],
  },
};

/** Two moves closer than this play one tick (key repeat, fast stick). */
const MIN_GAP_MS = 45;

const KINDS: Sfx[] = ["move", "accept", "back", "tab", "bump", "open", "toggle", "launch", "error"];

/** URLs of a theme's sound files, unknown keys dropped. */
export function themeSoundUrls(sounds: { [k in string]?: string }, base?: string): Partial<Record<Sfx, string>> {
  const out: Partial<Record<Sfx, string>> = {};
  for (const k of KINDS) {
    const f = sounds[k];
    if (f) out[k] = themeFile(f, base);
  }
  return out;
}

class SoundFx {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private noiseBuf: AudioBuffer | null = null;
  private lastMove = 0;
  private buffers = new Map<Sfx, AudioBuffer>();
  private themeGen = 0;
  enabled = true;
  /** 0 to 1. */
  volume = 0.6;
  /** False while the window is not in front or a game runs: no sound at all. */
  allowed = true;

  /** Loads the active theme's sounds; a missing or broken one keeps the synthesised sound. */
  async setThemeSounds(
    urls: Partial<Record<Sfx, string>>,
    fetcher: (u: string) => Promise<Response> = fetch,
  ): Promise<void> {
    const gen = ++this.themeGen;
    this.buffers.clear();
    const entries = Object.entries(urls) as [Sfx, string][];
    if (!entries.length) return;
    const ctx = this.context();
    if (!ctx) return;
    await Promise.all(
      entries.map(async ([k, url]) => {
        try {
          const buf = await ctx.decodeAudioData(await (await fetcher(url)).arrayBuffer());
          if (gen === this.themeGen) this.buffers.set(k, buf);
        } catch (e) {
          console.warn(`theme sound ${k}: ${e}`);
        }
      }),
    );
  }

  play(kind: Sfx): void {
    if (!this.enabled || !this.allowed || this.volume <= 0) return;
    if (kind === "move" || kind === "bump") {
      const now = performance.now();
      if (now - this.lastMove < MIN_GAP_MS) return;
      this.lastMove = now;
    }
    const ctx = this.context();
    if (!ctx || !this.master) return;
    if (ctx.state === "suspended") void ctx.resume();
    this.master.gain.value = this.volume * 0.9;
    const buf = this.buffers.get(kind);
    if (buf) {
      const src = ctx.createBufferSource();
      src.buffer = buf;
      src.connect(this.master);
      src.start(ctx.currentTime + 0.005);
      return;
    }
    const s = SOUNDS[kind];
    const t0 = ctx.currentTime + 0.005;
    for (const tone of s.tones) this.tone(ctx, tone, t0);
    if (s.noise) this.swish(ctx, s.noise, t0);
  }

  /** Frees the audio device while the interface sleeps (a game runs). */
  sleep(on: boolean): void {
    if (!this.ctx) return;
    void (on ? this.ctx.suspend() : this.ctx.resume()).catch(() => {});
  }

  private context(): AudioContext | null {
    if (this.ctx) return this.ctx;
    try {
      this.ctx = new AudioContext({ latencyHint: "interactive" });
    } catch {
      return null;
    }
    // A light compressor: several sounds at once never clip.
    const comp = this.ctx.createDynamicsCompressor();
    comp.threshold.value = -14;
    comp.ratio.value = 4;
    this.master = this.ctx.createGain();
    this.master.connect(comp).connect(this.ctx.destination);
    return this.ctx;
  }

  private tone(ctx: AudioContext, tone: Tone, t0: number): void {
    const start = t0 + (tone.at ?? 0);
    const end = start + tone.dur;
    const osc = ctx.createOscillator();
    osc.type = tone.type ?? "sine";
    osc.frequency.setValueAtTime(tone.f[0], start);
    if (tone.f[1] !== tone.f[0]) osc.frequency.exponentialRampToValueAtTime(tone.f[1], end);
    const g = ctx.createGain();
    // Short attack, exponential release: a click-free, rounded note.
    g.gain.setValueAtTime(0.0001, start);
    g.gain.exponentialRampToValueAtTime(tone.gain, start + Math.min(0.008, tone.dur / 4));
    g.gain.exponentialRampToValueAtTime(0.0001, end);
    osc.connect(g).connect(this.master!);
    osc.start(start);
    osc.stop(end + 0.02);
  }

  private swish(ctx: AudioContext, n: { dur: number; gain: number; band: [number, number] }, t0: number): void {
    if (!this.noiseBuf) {
      const len = Math.floor(ctx.sampleRate * 0.3);
      this.noiseBuf = ctx.createBuffer(1, len, ctx.sampleRate);
      const d = this.noiseBuf.getChannelData(0);
      for (let i = 0; i < len; i++) d[i] = Math.random() * 2 - 1;
    }
    const src = ctx.createBufferSource();
    src.buffer = this.noiseBuf;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.Q.value = 1.4;
    bp.frequency.setValueAtTime(n.band[0], t0);
    bp.frequency.exponentialRampToValueAtTime(n.band[1], t0 + n.dur);
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t0);
    g.gain.exponentialRampToValueAtTime(n.gain, t0 + n.dur * 0.35);
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + n.dur);
    src.connect(bp).connect(g).connect(this.master!);
    src.start(t0);
    src.stop(t0 + n.dur + 0.02);
  }
}

export const sfx = new SoundFx();
