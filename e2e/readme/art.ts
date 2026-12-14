// Illustrations of the made-up games (library.ts): a poster scene per game (the same scene for
// the cover and the backdrop), a logo (the marquee, transparent), and a pixel-art screenshot
// of its genre. Everything is drawn here, in SVG or a canvas, by Chromium: no real title, cover
// or logo is used. Each game's look comes from its title (theme + genre in library.ts) and a
// seed, so the art is the same on every run.

export type Theme =
  | "valley"
  | "sea"
  | "neon"
  | "space"
  | "desert"
  | "castle"
  | "ember"
  | "peaks"
  | "road"
  | "town"
  | "sky"
  | "jungle"
  | "underwater"
  | "cave"
  | "winter"
  | "factory"
  | "fair"
  | "train"
  | "swamp"
  | "moonbase"
  | "farm";
export type Genre =
  "Platform" | "Racing" | "Puzzle" | "Adventure" | "Action RPG" | "Shoot'em up" | "Sports" | "Fighting" | "Strategy";
/** The character of a close-up cover: a bust in front of the theme's scene, like the boxes of the time. */
export type Star = "knight" | "wizard" | "robot" | "fox" | "astronaut" | "ninja" | "monster" | "racer";
export type LogoStyle =
  "fantasy" | "arcade" | "cute" | "space" | "rally" | "pixel" | "neon" | "chrome" | "brush" | "horror" | "banner";

export interface Look {
  theme: Theme;
  genre: Genre;
  /** A prop that makes the title readable on the poster (a lighthouse for Little Lighthouse). */
  prop?: Prop;
  /** Which of the theme's compositions (SHOTS); by default one picked from the title. */
  shot?: number;
  /** A character in close-up in front of the scene, instead of a landscape poster. */
  star?: Star;
  /** The logo's lettering; by default one that suits the genre, picked from the title. */
  logo?: LogoStyle;
}
type Prop =
  | "lanterns"
  | "lighthouse"
  | "ship"
  | "castle"
  | "dragon"
  | "kites"
  | "comet"
  | "rocket"
  | "car"
  | "aurora"
  | "storm"
  | "clock"
  | "balloons"
  | "islands"
  | "bell"
  | "domes"
  | "volcano"
  | "planes"
  | "bubbles"
  | "owl"
  | "submarine"
  | "fireworks"
  | "rover";

export function seedOf(s: string): number {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return h >>> 0;
}

export function rng(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// ---- colours -------------------------------------------------------------------------------

function hex(c: string): [number, number, number] {
  const n = parseInt(c.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
function mix(a: string, b: string, t: number): string {
  const [r1, g1, b1] = hex(a);
  const [r2, g2, b2] = hex(b);
  const m = (x: number, y: number) => Math.round(x + (y - x) * t);
  return `#${((1 << 24) | (m(r1, r2) << 16) | (m(g1, g2) << 8) | m(b1, b2)).toString(16).slice(1)}`;
}

/** Sky top, sky bottom (horizon), far land, near land, accent (sun, lights), deep (foreground). */
interface Palette {
  top: string;
  bottom: string;
  far: string;
  near: string;
  accent: string;
  deep: string;
}

const PALETTES: Record<Theme, Palette[]> = {
  valley: [
    { top: "#4fa3e0", bottom: "#ffe2a8", far: "#7fb2c9", near: "#3f9a5a", accent: "#fff3b0", deep: "#1f5a3a" },
    { top: "#2c3e7a", bottom: "#ff9a6a", far: "#6a5a8e", near: "#c2603a", accent: "#ffd27a", deep: "#3a1f2e" },
    { top: "#ff9e7a", bottom: "#ffe6b8", far: "#d08a7a", near: "#d9822b", accent: "#fff7d6", deep: "#6a2a1a" },
  ],
  sea: [
    { top: "#13254f", bottom: "#f08a6a", far: "#3a3f6e", near: "#1e4f7a", accent: "#ffd8a0", deep: "#0b1a33" },
    { top: "#0a1230", bottom: "#3a5a9a", far: "#1c2a55", near: "#12305a", accent: "#e8f0ff", deep: "#050a1c" },
    { top: "#3fb0e8", bottom: "#c8f2ff", far: "#6ab0b8", near: "#1a8ab0", accent: "#fffbe0", deep: "#0a4a6a" },
  ],
  neon: [
    { top: "#0d0221", bottom: "#ff3c9a", far: "#2a0f4a", near: "#140630", accent: "#ffd23f", deep: "#07010f" },
    { top: "#020b24", bottom: "#00c2d1", far: "#0f2a4a", near: "#081530", accent: "#ff4fd8", deep: "#01040c" },
    { top: "#1a0630", bottom: "#ff8a3d", far: "#4a1a4a", near: "#1f0a2a", accent: "#fff36a", deep: "#0a0212" },
    { top: "#04120f", bottom: "#3dff9a", far: "#0f3a2a", near: "#06201a", accent: "#e0ff6a", deep: "#010806" },
  ],
  space: [
    { top: "#050816", bottom: "#2a1250", far: "#3a1a6a", near: "#1a0f33", accent: "#ff9f43", deep: "#05030c" },
    { top: "#02060f", bottom: "#0f3a5a", far: "#1a4a6a", near: "#0a1a2a", accent: "#7ef9ff", deep: "#01030a" },
    { top: "#12021f", bottom: "#5a1240", far: "#7a2a5a", near: "#2a0a22", accent: "#ffd166", deep: "#08010c" },
  ],
  desert: [
    { top: "#f2994a", bottom: "#ffe3a3", far: "#e0a46a", near: "#d4823f", accent: "#fff5d6", deep: "#7a3a1a" },
    { top: "#4a2a6a", bottom: "#ff8a5a", far: "#a0566a", near: "#c86a3a", accent: "#ffe08a", deep: "#3a1a2a" },
  ],
  castle: [
    { top: "#1a1f4a", bottom: "#e07a5f", far: "#4a4a7a", near: "#2a2f55", accent: "#ffe6a0", deep: "#0e1028" },
    { top: "#0f2a2a", bottom: "#9ac9a0", far: "#3a6a5a", near: "#1f4a3a", accent: "#f2f7d0", deep: "#0a1f18" },
    { top: "#2a0f2a", bottom: "#c0506a", far: "#5a2a4a", near: "#331a33", accent: "#ffc6a0", deep: "#14060f" },
  ],
  ember: [
    { top: "#1a0505", bottom: "#ff6a2a", far: "#5a1a14", near: "#2a0a08", accent: "#ffc23a", deep: "#0f0302" },
    { top: "#2a0a1a", bottom: "#ff8a3a", far: "#6a2a2a", near: "#33100f", accent: "#ffe07a", deep: "#120406" },
  ],
  peaks: [
    { top: "#1e3c72", bottom: "#c9e4ff", far: "#8aa8d0", near: "#4a6a9a", accent: "#ffffff", deep: "#1a2a4a" },
    { top: "#2a1a5a", bottom: "#f0a0d0", far: "#8a6ab0", near: "#5a4a8a", accent: "#fff0ff", deep: "#1f1440" },
    { top: "#04121f", bottom: "#1a4a5a", far: "#2a5a6a", near: "#123040", accent: "#7affc8", deep: "#020a12" },
  ],
  road: [
    { top: "#3a1a5a", bottom: "#ffb36a", far: "#8a4a7a", near: "#4a2a4a", accent: "#ffe66a", deep: "#1a0a1a" },
    { top: "#2a8ad0", bottom: "#e8f6ff", far: "#7aa0b8", near: "#5a8a5a", accent: "#ffffff", deep: "#2a3a2a" },
  ],
  town: [
    { top: "#6ac0f0", bottom: "#fff0d0", far: "#a0c8d8", near: "#e07a5f", accent: "#fff8e0", deep: "#5a2a2a" },
    { top: "#f7b267", bottom: "#fde9c9", far: "#d9a07a", near: "#7a5a9a", accent: "#fff6dc", deep: "#3a2a4a" },
  ],
  sky: [
    { top: "#3a8ee8", bottom: "#d8f0ff", far: "#ffffff", near: "#5ab06a", accent: "#fff8c0", deep: "#2a6a4a" },
    { top: "#ff8aa8", bottom: "#ffe8c8", far: "#fff4f0", near: "#9a6ad0", accent: "#fffbe8", deep: "#4a2a6a" },
  ],
  jungle: [
    { top: "#1f6a5a", bottom: "#d8f0a0", far: "#5a9a6a", near: "#2a7a3a", accent: "#ffe07a", deep: "#0a2a1a" },
    { top: "#0a2a3a", bottom: "#ff9a5a", far: "#3a5a4a", near: "#1a4a2a", accent: "#ffc23a", deep: "#04140c" },
  ],
  underwater: [
    { top: "#5ad0e8", bottom: "#0a2a5a", far: "#2a7ab0", near: "#1a4a7a", accent: "#c8fff0", deep: "#04122a" },
    { top: "#3ae0c0", bottom: "#06304a", far: "#1a8a9a", near: "#0f5a6a", accent: "#ffd0e0", deep: "#021820" },
  ],
  cave: [
    { top: "#0a0812", bottom: "#2a1a3a", far: "#3a2a4a", near: "#1a1022", accent: "#6af0ff", deep: "#050308" },
    { top: "#120a06", bottom: "#3a2010", far: "#4a2e1a", near: "#20120a", accent: "#ff9a3a", deep: "#080402" },
  ],
  winter: [
    { top: "#0f1a3a", bottom: "#4a6a9a", far: "#6a80b0", near: "#e8f0ff", accent: "#ffd27a", deep: "#1a2440" },
    { top: "#6a8ac8", bottom: "#f0e0f0", far: "#b0c0e0", near: "#ffffff", accent: "#ffb07a", deep: "#3a4a7a" },
  ],
  factory: [
    { top: "#3a2418", bottom: "#e0a060", far: "#7a5a40", near: "#4a3020", accent: "#ffc65a", deep: "#1a0e08" },
    { top: "#1a2a2a", bottom: "#a0b890", far: "#4a6050", near: "#2a3830", accent: "#e8c070", deep: "#0a1210" },
  ],
  fair: [
    { top: "#1a1040", bottom: "#ff7aa0", far: "#5a3a7a", near: "#2a1a4a", accent: "#ffe06a", deep: "#0a0620" },
    { top: "#3a8ad8", bottom: "#ffe0b0", far: "#8ab0d8", near: "#4a6a3a", accent: "#ff5a6a", deep: "#1a2a1a" },
  ],
  train: [
    { top: "#ff8a5a", bottom: "#ffe0a0", far: "#c07a6a", near: "#6a3a3a", accent: "#fff0c0", deep: "#2a1418" },
    { top: "#2a4a8a", bottom: "#a0d0f0", far: "#6a8ab0", near: "#3a5a4a", accent: "#ffffff", deep: "#14202a" },
  ],
  swamp: [
    { top: "#0a1a1a", bottom: "#4a7a5a", far: "#2a4a3a", near: "#14281e", accent: "#d0ff7a", deep: "#040a08" },
    { top: "#1a0a2a", bottom: "#7a5aa0", far: "#3a2a50", near: "#1a1028", accent: "#ffb0ff", deep: "#08040e" },
  ],
  moonbase: [
    { top: "#02040a", bottom: "#1a2030", far: "#5a6070", near: "#8a8e98", accent: "#7ad0ff", deep: "#2a2e38" },
    { top: "#0a0410", bottom: "#3a1a2a", far: "#6a4a50", near: "#a07a6a", accent: "#ffb05a", deep: "#3a2420" },
  ],
  farm: [
    { top: "#6ac0f0", bottom: "#fff4c8", far: "#9ac08a", near: "#e0b040", accent: "#fff8d0", deep: "#5a3a1a" },
    { top: "#ff9a6a", bottom: "#ffe8b0", far: "#c09a7a", near: "#c8902a", accent: "#fff0c0", deep: "#4a2414" },
  ],
};

/** How many compositions each theme has (sceneSvg). */
export const SHOTS: Record<Theme, number> = {
  valley: 2,
  sea: 3,
  neon: 2,
  space: 2,
  desert: 2,
  castle: 2,
  ember: 2,
  peaks: 2,
  road: 2,
  town: 2,
  sky: 2,
  jungle: 1,
  underwater: 1,
  cave: 1,
  winter: 1,
  factory: 1,
  fair: 1,
  train: 1,
  swamp: 1,
  moonbase: 1,
  farm: 1,
};

/** The composition a game gets: its own `shot`, or one picked from its title. */
export function shotOf(look: Look, title: string): number {
  return (look.shot ?? seedOf(title) >>> 11) % SHOTS[look.theme];
}

export function paletteOf(look: Look, title: string): Palette {
  const list = PALETTES[look.theme];
  return list[seedOf(title) % list.length];
}

// ---- scene pieces --------------------------------------------------------------------------

interface Ctx {
  w: number;
  h: number;
  r: () => number;
  p: Palette;
  defs: string[];
  id: number;
  /** Horizon line (y). */
  hz: number;
  /** Size unit: the shorter side. */
  u: number;
  /** Where the hero props go (x, as a fraction): the right on a backdrop, centred on a cover. */
  fx: number;
  wide: boolean;
  /** The little caped figure: on about half of the posters only, so they don't all look alike. */
  hero: boolean;
}

const uid = (c: Ctx, p: string) => `${p}${c.id++}`;

function ridge(c: Ctx, base: number, amp: number, rough: number, color: string, peaks = false): string {
  const n = 64;
  let pts: number[] = [];
  // Midpoint displacement for rocky ridges, sines for hills.
  if (peaks) {
    pts = new Array(n + 1).fill(0);
    let step = n;
    let a = amp;
    pts[0] = (c.r() - 0.5) * amp;
    pts[n] = (c.r() - 0.5) * amp;
    while (step > 1) {
      const half = step / 2;
      for (let i = half; i < n; i += step) pts[i] = (pts[i - half] + pts[i + half]) / 2 + (c.r() - 0.5) * a;
      a *= rough;
      step = half;
    }
  } else {
    const ph = [c.r() * 6, c.r() * 6, c.r() * 6];
    for (let i = 0; i <= n; i++) {
      const x = i / n;
      pts.push(
        (Math.sin(x * 3.1 + ph[0]) * 0.55 + Math.sin(x * 7.3 + ph[1]) * 0.3 + Math.sin(x * 13 + ph[2]) * 0.15) * amp,
      );
    }
  }
  let d = `M0 ${c.h} L0 ${(base - pts[0]).toFixed(1)}`;
  pts.forEach((v, i) => (d += ` L${((i / n) * c.w).toFixed(1)} ${(base - v).toFixed(1)}`));
  d += ` L${c.w} ${c.h} Z`;
  return `<path d="${d}" fill="${color}"/>`;
}

/** Snow caps: the same ridge drawn white, clipped to its top. */
function snowRidge(c: Ctx, base: number, amp: number, color: string): string {
  const state = c.r;
  const seed = Math.floor(c.r() * 1e9);
  const again = rng(seed);
  c.r = again;
  const body = ridge(c, base, amp, 0.55, color, true);
  c.r = rng(seed);
  const cap = ridge(c, base, amp, 0.55, "#ffffff", true);
  c.r = state;
  const id = uid(c, "snow");
  const line = base - amp * 0.18;
  let d = `M0 0 L${c.w} 0 L${c.w} ${line}`;
  for (let x = c.w; x > 0; x -= c.u * 0.025)
    d += ` L${x - c.u * 0.0125} ${line + (c.r() - 0.3) * amp * 0.35} L${x - c.u * 0.025} ${line}`;
  c.defs.push(`<clipPath id="${id}"><path d="${d} Z"/></clipPath>`);
  return body + `<g clip-path="url(#${id})" opacity=".9">${cap}</g>`;
}

function sky(c: Ctx): string {
  const id = uid(c, "sky");
  c.defs.push(
    `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c.p.top}"/><stop offset="${(c.hz / c.h).toFixed(2)}" stop-color="${c.p.bottom}"/><stop offset="1" stop-color="${c.p.bottom}"/></linearGradient>`,
  );
  return `<rect width="${c.w}" height="${c.h}" fill="url(#${id})"/>`;
}

function glow(c: Ctx, x: number, y: number, rad: number, color: string, op = 0.6): string {
  const id = uid(c, "glow");
  c.defs.push(
    `<radialGradient id="${id}"><stop offset="0" stop-color="${color}" stop-opacity="${op}"/><stop offset="1" stop-color="${color}" stop-opacity="0"/></radialGradient>`,
  );
  return `<circle cx="${x}" cy="${y}" r="${rad}" fill="url(#${id})"/>`;
}

function sun(c: Ctx, x: number, y: number, rad: number): string {
  return glow(c, x, y, rad * 3.2, c.p.accent, 0.55) + `<circle cx="${x}" cy="${y}" r="${rad}" fill="${c.p.accent}"/>`;
}

function synthSun(c: Ctx, x: number, y: number, rad: number): string {
  const g = uid(c, "ss");
  const m = uid(c, "ssm");
  let bars = "";
  for (let i = 0; i < 7; i++) {
    const yy = y + rad * (0.05 + i * 0.14);
    bars += `<rect x="${x - rad}" y="${yy}" width="${rad * 2}" height="${rad * (0.02 + i * 0.012)}" fill="black"/>`;
  }
  c.defs.push(
    `<linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c.p.accent}"/><stop offset="1" stop-color="${c.p.bottom}"/></linearGradient>`,
    `<mask id="${m}"><rect x="0" y="0" width="${c.w}" height="${c.h}" fill="white"/>${bars}</mask>`,
  );
  return (
    glow(c, x, y, rad * 2.6, c.p.bottom, 0.5) +
    `<circle cx="${x}" cy="${y}" r="${rad}" fill="url(#${g})" mask="url(#${m})"/>`
  );
}

function moon(c: Ctx, x: number, y: number, rad: number): string {
  let craters = "";
  for (let i = 0; i < 5; i++) {
    const a = c.r() * Math.PI * 2;
    const d = c.r() * rad * 0.6;
    craters += `<circle cx="${x + Math.cos(a) * d}" cy="${y + Math.sin(a) * d}" r="${rad * (0.08 + c.r() * 0.14)}" fill="#000" opacity=".08"/>`;
  }
  return (
    glow(c, x, y, rad * 3, c.p.accent, 0.35) + `<circle cx="${x}" cy="${y}" r="${rad}" fill="${c.p.accent}"/>` + craters
  );
}

function planet(c: Ctx, x: number, y: number, rad: number, col: string, ring: boolean): string {
  const g = uid(c, "pl");
  c.defs.push(
    `<radialGradient id="${g}" cx=".35" cy=".3" r=".8"><stop offset="0" stop-color="${mix(col, "#ffffff", 0.45)}"/><stop offset=".6" stop-color="${col}"/><stop offset="1" stop-color="${mix(col, "#000000", 0.7)}"/></radialGradient>`,
  );
  let bands = "";
  const cl = uid(c, "pc");
  c.defs.push(`<clipPath id="${cl}"><circle cx="${x}" cy="${y}" r="${rad}"/></clipPath>`);
  for (let i = 0; i < 4; i++) {
    const yy = y - rad + c.r() * rad * 2;
    bands += `<rect x="${x - rad}" y="${yy}" width="${rad * 2}" height="${rad * (0.05 + c.r() * 0.12)}" fill="#fff" opacity=".12"/>`;
  }
  const back = ring
    ? `<ellipse cx="${x}" cy="${y}" rx="${rad * 1.9}" ry="${rad * 0.42}" fill="none" stroke="${mix(col, "#ffffff", 0.6)}" stroke-width="${rad * 0.12}" opacity=".55" transform="rotate(-14 ${x} ${y})"/>`
    : "";
  const front = ring
    ? `<path d="M${x - rad * 1.9} ${y} A${rad * 1.9} ${rad * 0.42} 0 0 0 ${x + rad * 1.9} ${y}" fill="none" stroke="${mix(col, "#ffffff", 0.7)}" stroke-width="${rad * 0.12}" opacity=".9" transform="rotate(-14 ${x} ${y})"/>`
    : "";
  return (
    glow(c, x, y, rad * 1.6, col, 0.3) +
    back +
    `<circle cx="${x}" cy="${y}" r="${rad}" fill="url(#${g})"/><g clip-path="url(#${cl})">${bands}</g>` +
    front
  );
}

function stars(c: Ctx, n: number, maxY: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const big = c.r() < 0.06;
    s += `<circle cx="${(c.r() * c.w).toFixed(1)}" cy="${(c.r() * maxY).toFixed(1)}" r="${(big ? 1.6 + c.r() * 1.6 : 0.5 + c.r()) * (c.u / 900)}" fill="#fff" opacity="${(0.35 + c.r() * 0.65).toFixed(2)}"/>`;
  }
  return s;
}

function cloud(c: Ctx, x: number, y: number, s: number, col: string, op: number): string {
  let b = "";
  const n = 5 + Math.floor(c.r() * 3);
  for (let i = 0; i < n; i++) {
    const dx = (i / (n - 1) - 0.5) * s * 2.2;
    const rr = s * (0.35 + Math.sin((i / (n - 1)) * Math.PI) * 0.45 + c.r() * 0.15);
    b += `<circle cx="${x + dx}" cy="${y - rr * 0.5}" r="${rr}"/>`;
  }
  b += `<rect x="${x - s * 1.1}" y="${y - s * 0.3}" width="${s * 2.2}" height="${s * 0.3}" rx="${s * 0.15}"/>`;
  return `<g fill="${col}" opacity="${op}">${b}</g>`;
}

function clouds(c: Ctx, n: number, minY: number, maxY: number, col = "#ffffff", op = 0.85): string {
  let s = "";
  for (let i = 0; i < n; i++)
    s += cloud(c, c.r() * c.w, minY + c.r() * (maxY - minY), c.u * (0.05 + c.r() * 0.07), col, op);
  return s;
}

function pines(c: Ctx, base: number, n: number, size: number, col: string, x0 = 0, x1 = 1): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = (x0 + c.r() * (x1 - x0)) * c.w;
    const hh = size * (0.6 + c.r() * 0.7);
    const y = base + c.r() * size * 0.3;
    const ww = hh * 0.42;
    s += `<path d="M${x} ${y - hh} L${x + ww * 0.6} ${y - hh * 0.55} L${x + ww * 0.35} ${y - hh * 0.55} L${x + ww} ${y - hh * 0.1} L${x - ww} ${y - hh * 0.1} L${x - ww * 0.35} ${y - hh * 0.55} L${x - ww * 0.6} ${y - hh * 0.55} Z" fill="${col}"/><rect x="${x - ww * 0.08}" y="${y - hh * 0.12}" width="${ww * 0.16}" height="${hh * 0.14}" fill="${col}"/>`;
  }
  return s;
}

function roundTrees(c: Ctx, base: number, n: number, size: number, col: string, leaf: string, x0 = 0, x1 = 1): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = (x0 + c.r() * (x1 - x0)) * c.w;
    const hh = size * (0.7 + c.r() * 0.6);
    s += `<rect x="${x - hh * 0.05}" y="${base - hh * 0.55}" width="${hh * 0.1}" height="${hh * 0.6}" fill="${col}"/><circle cx="${x}" cy="${base - hh * 0.7}" r="${hh * 0.32}" fill="${leaf}"/><circle cx="${x - hh * 0.2}" cy="${base - hh * 0.55}" r="${hh * 0.22}" fill="${leaf}"/><circle cx="${x + hh * 0.2}" cy="${base - hh * 0.56}" r="${hh * 0.24}" fill="${leaf}"/><circle cx="${x - hh * 0.1}" cy="${base - hh * 0.8}" r="${hh * 0.12}" fill="#fff" opacity=".12"/>`;
  }
  return s;
}

/** A small caped figure looking at the scene: the player. */
function hero(c: Ctx, x: number, base: number, s: number, col: string, flip = false): string {
  if (!c.hero) return "";
  const t = flip ? `translate(${x * 2} 0) scale(-1 1)` : "";
  return `<g transform="${t}" fill="${col}"><path d="M${x - s * 0.12} ${base} L${x - s * 0.1} ${base - s * 0.45} L${x - s * 0.22} ${base - s * 0.5} L${x - s * 0.34} ${base - s * 0.02} Q${x - s * 0.15} ${base - s * 0.12} ${x - s * 0.02} ${base} Z"/><rect x="${x - s * 0.12}" y="${base - s * 0.75}" width="${s * 0.24}" height="${s * 0.45}" rx="${s * 0.08}"/><rect x="${x - s * 0.1}" y="${base - s * 0.34}" width="${s * 0.08}" height="${s * 0.34}"/><rect x="${x + s * 0.02}" y="${base - s * 0.34}" width="${s * 0.08}" height="${s * 0.34}"/><circle cx="${x}" cy="${base - s * 0.86}" r="${s * 0.12}"/><path d="M${x + s * 0.1} ${base - s * 0.62} L${x + s * 0.42} ${base - s * 0.98} L${x + s * 0.45} ${base - s * 0.95} L${x + s * 0.13} ${base - s * 0.56} Z"/></g>`;
}

function castle(c: Ctx, x: number, base: number, s: number, col: string, lit: string): string {
  let g = "";
  const tower = (tx: number, tw: number, th: number) => {
    g += `<rect x="${tx - tw / 2}" y="${base - th}" width="${tw}" height="${th}"/>`;
    g += `<path d="M${tx - tw * 0.62} ${base - th} L${tx} ${base - th - tw * 1.3} L${tx + tw * 0.62} ${base - th} Z"/>`;
    g += `<path d="M${tx} ${base - th - tw * 1.3} l0 ${-tw * 0.5} l${tw * 0.45} ${tw * 0.15} l${-tw * 0.45} ${tw * 0.15}" />`;
  };
  g += `<rect x="${x - s * 0.55}" y="${base - s * 0.42}" width="${s * 1.1}" height="${s * 0.42}"/>`;
  for (let i = 0; i < 9; i++)
    g += `<rect x="${x - s * 0.55 + i * s * 0.1375}" y="${base - s * 0.48}" width="${s * 0.07}" height="${s * 0.07}"/>`;
  tower(x - s * 0.55, s * 0.18, s * 0.7);
  tower(x + s * 0.55, s * 0.18, s * 0.66);
  tower(x - s * 0.15, s * 0.16, s * 0.85);
  tower(x + s * 0.2, s * 0.22, s * 1.05);
  let w = "";
  for (let i = 0; i < 9; i++) {
    const wx = x - s * 0.5 + c.r() * s;
    const wy = base - s * (0.15 + c.r() * 0.7);
    w += `<rect x="${wx}" y="${wy}" width="${s * 0.03}" height="${s * 0.05}" rx="${s * 0.015}" fill="${lit}"/>`;
  }
  return `<g fill="${col}">${g}</g>${glow(c, x, base - s * 0.5, s * 0.9, lit, 0.12)}${w}`;
}

function lighthouse(c: Ctx, x: number, base: number, s: number): string {
  const beam = uid(c, "beam");
  c.defs.push(
    `<linearGradient id="${beam}" x1="0" x2="1"><stop offset="0" stop-color="${c.p.accent}" stop-opacity=".75"/><stop offset="1" stop-color="${c.p.accent}" stop-opacity="0"/></linearGradient>`,
  );
  const top = base - s;
  const lw = s * 0.11;
  let stripes = "";
  for (let i = 0; i < 4; i++) {
    const y0 = base - s * 0.2 - i * s * 0.2;
    const k0 = (base - y0) / s;
    const k1 = (base - y0 + s * 0.1) / s;
    const w0 = s * 0.16 - k0 * s * 0.06;
    const w1 = s * 0.16 - k1 * s * 0.06;
    stripes += `<path d="M${x - w0} ${y0} L${x + w0} ${y0} L${x + w1} ${y0 - s * 0.1} L${x - w1} ${y0 - s * 0.1} Z" fill="#c8323a"/>`;
  }
  return (
    `<path d="M${x} ${top + s * 0.05} L${x + c.w} ${top - s * 0.35} L${x + c.w} ${top + s * 0.45} Z" fill="url(#${beam})"/>` +
    `<path d="M${x} ${top + s * 0.05} L${x - c.w * 0.6} ${top - s * 0.2} L${x - c.w * 0.6} ${top + s * 0.2} Z" fill="url(#${beam})" opacity=".35"/>` +
    `<path d="M${x - s * 0.16} ${base} L${x + s * 0.16} ${base} L${x + s * 0.1} ${top + s * 0.12} L${x - s * 0.1} ${top + s * 0.12} Z" fill="#f4efe6"/>` +
    stripes +
    `<rect x="${x - lw * 0.8}" y="${top}" width="${lw * 1.6}" height="${s * 0.12}" fill="${c.p.accent}"/>` +
    glow(c, x, top + s * 0.06, s * 0.3, c.p.accent, 0.8) +
    `<path d="M${x - lw} ${top} L${x} ${top - s * 0.08} L${x + lw} ${top} Z" fill="${c.p.deep}"/>` +
    `<rect x="${x - s * 0.15}" y="${top + s * 0.12}" width="${s * 0.3}" height="${s * 0.025}" fill="${c.p.deep}"/>`
  );
}

function ship(c: Ctx, x: number, base: number, s: number, col: string, sail: string): string {
  return (
    `<path d="M${x - s * 0.5} ${base - s * 0.12} L${x + s * 0.55} ${base - s * 0.12} L${x + s * 0.4} ${base} L${x - s * 0.38} ${base} Z" fill="${col}"/>` +
    `<rect x="${x - s * 0.015}" y="${base - s * 0.95}" width="${s * 0.03}" height="${s * 0.85}" fill="${col}"/>` +
    `<path d="M${x + s * 0.03} ${base - s * 0.9} Q${x + s * 0.42} ${base - s * 0.55} ${x + s * 0.03} ${base - s * 0.2} Z" fill="${sail}"/>` +
    `<path d="M${x - s * 0.03} ${base - s * 0.8} Q${x - s * 0.36} ${base - s * 0.5} ${x - s * 0.03} ${base - s * 0.22} Z" fill="${sail}" opacity=".85"/>` +
    `<path d="M${x} ${base - s * 0.95} l${s * 0.18} ${s * 0.05} l${-s * 0.18} ${s * 0.05} Z" fill="${c.p.accent}"/>`
  );
}

function water(c: Ctx, top: number): string {
  const g = uid(c, "wat");
  c.defs.push(
    `<linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${mix(c.p.near, c.p.bottom, 0.35)}"/><stop offset="1" stop-color="${c.p.deep}"/></linearGradient>`,
  );
  let lines = "";
  for (let i = 0; i < 40; i++) {
    const y = top + Math.pow(c.r(), 1.6) * (c.h - top);
    const len = c.u * (0.02 + c.r() * 0.08) * (1 + ((y - top) / (c.h - top)) * 2);
    lines += `<rect x="${c.r() * c.w}" y="${y}" width="${len}" height="${Math.max(1, c.u * 0.003)}" rx="1" fill="${c.p.accent}" opacity="${(0.15 + c.r() * 0.35).toFixed(2)}"/>`;
  }
  return `<rect x="0" y="${top}" width="${c.w}" height="${c.h - top}" fill="url(#${g})"/>${lines}`;
}

function skyline(c: Ctx, base: number, maxH: number, col: string, lit: string, density = 1): string {
  let b = "";
  let w = "";
  let x = -c.u * 0.02;
  while (x < c.w) {
    const bw = c.u * (0.04 + c.r() * 0.07);
    const bh = maxH * (0.25 + c.r() * 0.75) * (Math.abs(x / c.w - c.fx) < 0.18 ? 1.25 : 1);
    b += `<rect x="${x}" y="${base - bh}" width="${bw}" height="${bh}"/>`;
    if (c.r() < 0.3)
      b += `<rect x="${x + bw * 0.45}" y="${base - bh - c.u * 0.04}" width="${c.u * 0.004}" height="${c.u * 0.04}"/>`;
    const cols = Math.max(2, Math.floor(bw / (c.u * 0.012)));
    for (let row = base - bh + c.u * 0.012; row < base - c.u * 0.01; row += c.u * 0.018) {
      for (let k = 0; k < cols; k++) {
        if (c.r() < 0.32 * density)
          w += `<rect x="${x + (k + 0.3) * (bw / cols)}" y="${row}" width="${(bw / cols) * 0.45}" height="${c.u * 0.007}" fill="${c.r() < 0.2 ? c.p.accent : lit}" opacity="${(0.5 + c.r() * 0.5).toFixed(2)}"/>`;
      }
    }
    x += bw + c.u * 0.004;
  }
  return `<g fill="${col}">${b}</g>${w}`;
}

function grid(c: Ctx, top: number, col: string): string {
  let l = `<rect x="0" y="${top}" width="${c.w}" height="${c.h - top}" fill="${c.p.deep}"/>`;
  const vx = c.w * c.fx;
  for (let i = -24; i <= 24; i++)
    l += `<line x1="${vx}" y1="${top}" x2="${vx + i * c.w * 0.12}" y2="${c.h}" stroke="${col}" stroke-width="${c.u * 0.002}" opacity=".7"/>`;
  for (let i = 1; i < 16; i++) {
    const y = top + Math.pow(i / 15, 2.2) * (c.h - top);
    l += `<line x1="0" y1="${y}" x2="${c.w}" y2="${y}" stroke="${col}" stroke-width="${c.u * 0.002}" opacity=".7"/>`;
  }
  return l + glow(c, vx, top, c.u * 0.6, col, 0.25);
}

function road(c: Ctx, top: number): string {
  const vx = c.w * c.fx;
  const bw = c.w * (c.wide ? 0.9 : 1.6);
  let s = `<path d="M${vx - c.u * 0.01} ${top} L${vx + c.u * 0.01} ${top} L${vx + bw / 2} ${c.h} L${vx - bw / 2} ${c.h} Z" fill="#2a2630"/>`;
  s += `<path d="M${vx - c.u * 0.01} ${top} L${vx - bw / 2} ${c.h} L${vx - bw / 2 - c.u * 0.05} ${c.h} Z" fill="#e8e0d0" opacity=".8"/>`;
  s += `<path d="M${vx + c.u * 0.01} ${top} L${vx + bw / 2} ${c.h} L${vx + bw / 2 + c.u * 0.05} ${c.h} Z" fill="#e8e0d0" opacity=".8"/>`;
  for (let i = 0; i < 9; i++) {
    const t0 = Math.pow(i / 9, 2);
    const t1 = Math.pow((i + 0.5) / 9, 2);
    const y0 = top + t0 * (c.h - top);
    const y1 = top + t1 * (c.h - top);
    const w0 = c.u * 0.002 + t0 * c.u * 0.025;
    const w1 = c.u * 0.002 + t1 * c.u * 0.025;
    s += `<path d="M${vx - w0} ${y0} L${vx + w0} ${y0} L${vx + w1} ${y1} L${vx - w1} ${y1} Z" fill="${c.p.accent}"/>`;
  }
  return s;
}

function car(c: Ctx, x: number, base: number, s: number, body: string): string {
  return (
    `<ellipse cx="${x}" cy="${base}" rx="${s * 0.62}" ry="${s * 0.06}" fill="#000" opacity=".35"/>` +
    `<rect x="${x - s * 0.55}" y="${base - s * 0.14}" width="${s * 0.22}" height="${s * 0.16}" rx="${s * 0.04}" fill="#111"/>` +
    `<rect x="${x + s * 0.33}" y="${base - s * 0.14}" width="${s * 0.22}" height="${s * 0.16}" rx="${s * 0.04}" fill="#111"/>` +
    `<path d="M${x - s * 0.6} ${base - s * 0.08} L${x - s * 0.58} ${base - s * 0.3} L${x - s * 0.32} ${base - s * 0.52} L${x + s * 0.32} ${base - s * 0.52} L${x + s * 0.58} ${base - s * 0.3} L${x + s * 0.6} ${base - s * 0.08} Z" fill="${body}"/>` +
    `<path d="M${x - s * 0.27} ${base - s * 0.48} L${x + s * 0.27} ${base - s * 0.48} L${x + s * 0.4} ${base - s * 0.32} L${x - s * 0.4} ${base - s * 0.32} Z" fill="#1a1a2a" opacity=".85"/>` +
    `<rect x="${x - s * 0.55}" y="${base - s * 0.26}" width="${s * 0.22}" height="${s * 0.06}" rx="${s * 0.02}" fill="#ff2a3a"/>` +
    `<rect x="${x + s * 0.33}" y="${base - s * 0.26}" width="${s * 0.22}" height="${s * 0.06}" rx="${s * 0.02}" fill="#ff2a3a"/>` +
    glow(c, x - s * 0.44, base - s * 0.23, s * 0.25, "#ff2a3a", 0.5) +
    glow(c, x + s * 0.44, base - s * 0.23, s * 0.25, "#ff2a3a", 0.5) +
    `<rect x="${x - s * 0.62}" y="${base - s * 0.58}" width="${s * 1.24}" height="${s * 0.05}" rx="${s * 0.02}" fill="${mix(body, "#000000", 0.4)}"/>` +
    `<rect x="${x - s * 0.12}" y="${base - s * 0.2}" width="${s * 0.24}" height="${s * 0.06}" fill="#f2f2f2"/>`
  );
}

function rocket(c: Ctx, x: number, y: number, s: number, ang: number): string {
  const flame = uid(c, "fl");
  c.defs.push(
    `<linearGradient id="${flame}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff6c0"/><stop offset=".4" stop-color="${c.p.accent}"/><stop offset="1" stop-color="${c.p.accent}" stop-opacity="0"/></linearGradient>`,
  );
  return `<g transform="translate(${x} ${y}) rotate(${ang})">${glow(c, 0, s * 0.7, s * 0.6, c.p.accent, 0.5)}<path d="M${-s * 0.1} ${s * 0.38} L${s * 0.1} ${s * 0.38} L0 ${s * 1.2} Z" fill="url(#${flame})"/><path d="M0 ${-s * 0.6} C${s * 0.22} ${-s * 0.35} ${s * 0.2} ${s * 0.1} ${s * 0.14} ${s * 0.4} L${-s * 0.14} ${s * 0.4} C${-s * 0.2} ${s * 0.1} ${-s * 0.22} ${-s * 0.35} 0 ${-s * 0.6} Z" fill="#eef1f6"/><path d="M${-s * 0.14} ${s * 0.1} L${-s * 0.32} ${s * 0.45} L${-s * 0.12} ${s * 0.38} Z" fill="#d6455a"/><path d="M${s * 0.14} ${s * 0.1} L${s * 0.32} ${s * 0.45} L${s * 0.12} ${s * 0.38} Z" fill="#d6455a"/><circle cx="0" cy="${-s * 0.15}" r="${s * 0.08}" fill="#3ab0d8" stroke="#9aa6b8" stroke-width="${s * 0.03}"/></g>`;
}

function comet(c: Ctx, x: number, y: number, s: number, ang: number): string {
  const g = uid(c, "cm");
  c.defs.push(
    `<linearGradient id="${g}" x1="0" x2="1"><stop offset="0" stop-color="${c.p.accent}" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient>`,
  );
  return `<g transform="translate(${x} ${y}) rotate(${ang})"><path d="M${-s * 3} ${-s * 0.05} L0 ${-s * 0.22} L0 ${s * 0.22} L${-s * 3} ${s * 0.05} Z" fill="url(#${g})"/>${glow(c, 0, 0, s * 0.8, c.p.accent, 0.7)}<circle r="${s * 0.2}" fill="#fff"/></g>`;
}

function lanterns(c: Ctx, n: number, y0: number, y1: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const y = y0 + c.r() * (y1 - y0);
    const k = c.u * (0.012 + c.r() * 0.02);
    s +=
      glow(c, x, y, k * 3, "#ffb347", 0.45) +
      `<rect x="${x - k * 0.5}" y="${y - k * 0.7}" width="${k}" height="${k * 1.4}" rx="${k * 0.35}" fill="#ffcf6a"/>`;
  }
  return s;
}

function kites(c: Ctx, n: number): string {
  let s = "";
  const cols = ["#e63946", "#ffb703", "#8ecae6", "#f28482"];
  for (let i = 0; i < n; i++) {
    const x = c.w * (0.15 + c.r() * 0.75);
    const y = c.h * (0.1 + c.r() * 0.35);
    const k = c.u * (0.03 + c.r() * 0.05) * (i === 0 ? 1.8 : 1);
    const col = i === 0 ? "#d62839" : cols[i % cols.length];
    s += `<g transform="rotate(${-15 + c.r() * 30} ${x} ${y})"><path d="M${x} ${y - k} L${x + k * 0.7} ${y} L${x} ${y + k * 1.4} L${x - k * 0.7} ${y} Z" fill="${col}"/><path d="M${x} ${y - k} L${x} ${y + k * 1.4} M${x - k * 0.7} ${y} L${x + k * 0.7} ${y}" stroke="#fff" stroke-opacity=".5" stroke-width="${k * 0.04}"/><path d="M${x} ${y + k * 1.4} q${k * 0.4} ${k * 0.8} 0 ${k * 1.6} t0 ${k * 1.6}" fill="none" stroke="${col}" stroke-width="${k * 0.05}"/></g>`;
  }
  return s;
}

function dragon(c: Ctx, x: number, y: number, s: number, col: string): string {
  return `<g fill="${col}" transform="translate(${x} ${y}) scale(${s / 100})"><path d="M-70 8 C-40 -2 -20 0 0 6 C20 0 40 -4 62 -14 L74 -22 L70 -10 L84 -8 L68 -2 C50 8 30 14 10 16 C-10 22 -40 20 -60 30 L-100 40 L-74 22 Z"/><path d="M-10 4 C-30 -40 -60 -60 -100 -64 C-80 -50 -74 -40 -76 -28 C-60 -32 -52 -20 -50 -8 C-36 -14 -24 -6 -18 6 Z"/><path d="M14 4 C10 -36 30 -66 60 -84 C52 -64 54 -50 60 -40 C46 -38 44 -24 46 -14 C34 -16 24 -6 22 6 Z"/></g>`;
}

function birds(c: Ctx, n: number, col: string): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const y = c.h * (0.1 + c.r() * 0.3);
    const k = c.u * (0.01 + c.r() * 0.012);
    s += `<path d="M${x - k} ${y} Q${x - k * 0.5} ${y - k * 0.6} ${x} ${y} Q${x + k * 0.5} ${y - k * 0.6} ${x + k} ${y}" fill="none" stroke="${col}" stroke-width="${k * 0.22}" stroke-linecap="round"/>`;
  }
  return s;
}

function aurora(c: Ctx): string {
  let s = "";
  const cols = [c.p.accent, "#58e0ff", "#b77aff"];
  for (let i = 0; i < 3; i++) {
    const g = uid(c, "au");
    c.defs.push(
      `<linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${cols[i]}" stop-opacity="0"/><stop offset=".7" stop-color="${cols[i]}" stop-opacity=".55"/><stop offset="1" stop-color="${cols[i]}" stop-opacity="0"/></linearGradient>`,
    );
    const y = c.h * (0.12 + i * 0.07);
    const a = c.u * 0.08;
    let d = `M0 ${y}`;
    for (let k = 1; k <= 8; k++)
      d += ` S${(k - 0.5) * (c.w / 8)} ${y + (c.r() - 0.5) * a * 3} ${k * (c.w / 8)} ${y + (c.r() - 0.5) * a}`;
    s += `<path d="${d} L${c.w} ${y + c.h * 0.22} L0 ${y + c.h * 0.22} Z" fill="url(#${g})" opacity=".8"/>`;
  }
  return s;
}

function houses(c: Ctx, base: number, n: number, s: number, cols: string[], x0 = 0, x1 = 1): string {
  let g = "";
  for (let i = 0; i < n; i++) {
    const x = (x0 + (i / n) * (x1 - x0)) * c.w + c.r() * s * 0.2;
    const w = s * (0.5 + c.r() * 0.4);
    const h = s * (0.5 + c.r() * 0.6);
    const col = cols[Math.floor(c.r() * cols.length)];
    const roof = mix(col, "#000000", 0.35);
    g += `<rect x="${x}" y="${base - h}" width="${w}" height="${h}" fill="${col}"/><path d="M${x - w * 0.1} ${base - h} L${x + w / 2} ${base - h - w * 0.55} L${x + w * 1.1} ${base - h} Z" fill="${roof}"/>`;
    if (c.r() < 0.6)
      g += `<rect x="${x + w * 0.7}" y="${base - h - w * 0.5}" width="${w * 0.12}" height="${w * 0.3}" fill="${roof}"/>`;
    for (let k = 0; k < 2; k++)
      g += `<rect x="${x + w * (0.18 + k * 0.42)}" y="${base - h * 0.75}" width="${w * 0.22}" height="${w * 0.22}" rx="${w * 0.03}" fill="${c.p.accent}" opacity=".9"/>`;
    g += `<rect x="${x + w * 0.4}" y="${base - h * 0.35}" width="${w * 0.2}" height="${h * 0.35}" fill="${roof}"/>`;
  }
  return g;
}

function clockTower(c: Ctx, x: number, base: number, s: number, col: string): string {
  return (
    `<rect x="${x - s * 0.12}" y="${base - s}" width="${s * 0.24}" height="${s}" fill="${col}"/>` +
    `<path d="M${x - s * 0.17} ${base - s} L${x} ${base - s * 1.3} L${x + s * 0.17} ${base - s} Z" fill="${mix(col, "#000000", 0.35)}"/>` +
    `<circle cx="${x}" cy="${base - s * 0.8}" r="${s * 0.09}" fill="${c.p.accent}" stroke="${mix(col, "#000000", 0.4)}" stroke-width="${s * 0.015}"/>` +
    `<path d="M${x} ${base - s * 0.8} l0 ${-s * 0.065} M${x} ${base - s * 0.8} l${s * 0.05} ${s * 0.02}" stroke="#333" stroke-width="${s * 0.012}"/>`
  );
}

function balloons(c: Ctx, n: number): string {
  let s = "";
  const cols = ["#ef476f", "#ffd166", "#06d6a0", "#118ab2", "#f78c6b"];
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const y = c.h * (0.1 + c.r() * 0.4);
    const k = c.u * (0.02 + c.r() * 0.03);
    const col = cols[i % cols.length];
    s += `<path d="M${x} ${y + k * 1.1} q${-k * 0.3} ${k} 0 ${k * 2}" fill="none" stroke="#fff" stroke-opacity=".6" stroke-width="${k * 0.05}"/><ellipse cx="${x}" cy="${y}" rx="${k * 0.85}" ry="${k * 1.05}" fill="${col}"/><ellipse cx="${x - k * 0.3}" cy="${y - k * 0.4}" rx="${k * 0.2}" ry="${k * 0.3}" fill="#fff" opacity=".4"/>`;
  }
  return s;
}

function bubbles(c: Ctx, n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const y = c.h * (0.05 + c.r() * 0.7);
    const k = c.u * (0.015 + c.r() * 0.05);
    s += `<circle cx="${x}" cy="${y}" r="${k}" fill="#bff3ff" fill-opacity=".18" stroke="#ffffff" stroke-opacity=".7" stroke-width="${k * 0.06}"/><circle cx="${x - k * 0.35}" cy="${y - k * 0.35}" r="${k * 0.18}" fill="#fff" opacity=".8"/>`;
  }
  return s;
}

function island(c: Ctx, x: number, y: number, s: number): string {
  return (
    `<path d="M${x - s * 0.6} ${y} Q${x} ${y - s * 0.1} ${x + s * 0.6} ${y} L${x + s * 0.3} ${y + s * 0.25} L${x + s * 0.1} ${y + s * 0.5} L${x - s * 0.15} ${y + s * 0.3} L${x - s * 0.4} ${y + s * 0.2} Z" fill="${mix(c.p.deep, "#8a6a4a", 0.5)}"/>` +
    `<path d="M${x - s * 0.62} ${y + s * 0.01} Q${x} ${y - s * 0.14} ${x + s * 0.62} ${y + s * 0.01} L${x + s * 0.6} ${y + s * 0.06} Q${x} ${y - s * 0.04} ${x - s * 0.6} ${y + s * 0.06} Z" fill="${c.p.near}"/>` +
    roundTrees(c, y, 2, s * 0.35, mix(c.p.deep, "#000000", 0.3), c.p.near, (x - s * 0.4) / c.w, (x + s * 0.4) / c.w)
  );
}

function paperPlane(c: Ctx, x: number, y: number, s: number, ang: number): string {
  return `<g transform="translate(${x} ${y}) rotate(${ang})"><path d="M0 0 L${s} ${-s * 0.35} L${s * 0.2} ${s * 0.08} Z" fill="#ffffff"/><path d="M${s * 0.2} ${s * 0.08} L${s} ${-s * 0.35} L${s * 0.32} ${s * 0.3} Z" fill="#dfe6f0"/><path d="M${-s * 1.6} ${s * 0.3} q${s * 0.5} ${-s * 0.3} ${s * 1.4} ${-s * 0.25}" fill="none" stroke="#fff" stroke-opacity=".6" stroke-width="${s * 0.03}" stroke-dasharray="${s * 0.1} ${s * 0.08}"/></g>`;
}

function volcano(c: Ctx, x: number, base: number, s: number): string {
  const lava = uid(c, "lv");
  c.defs.push(
    `<linearGradient id="${lava}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe07a"/><stop offset=".4" stop-color="#ff6a2a"/><stop offset="1" stop-color="#ff6a2a" stop-opacity="0"/></linearGradient>`,
  );
  let smoke = "";
  for (let i = 0; i < 7; i++)
    smoke += `<circle cx="${x + (c.r() - 0.3) * s * 0.5 + i * s * 0.06}" cy="${base - s - i * s * 0.14}" r="${s * (0.08 + i * 0.03)}" fill="${c.p.far}" opacity="${0.55 - i * 0.06}"/>`;
  return (
    smoke +
    glow(c, x, base - s, s * 0.8, "#ff7a2a", 0.6) +
    `<path d="M${x - s * (0.9 + c.r() * 0.6)} ${base} Q${x - s * 0.5} ${base - s * (0.35 + c.r() * 0.2)} ${x - s * 0.16} ${base - s} L${x + s * 0.16} ${base - s} Q${x + s * 0.55} ${base - s * (0.3 + c.r() * 0.3)} ${x + s * (0.9 + c.r() * 0.7)} ${base} Z" fill="${c.p.near}"/>` +
    `<path d="M${x - s * 0.14} ${base - s} L${x + s * 0.14} ${base - s} L${x + s * 0.05} ${base - s * 0.5} L${x + s * 0.2} ${base - s * 0.1} L${x - s * 0.02} ${base - s * 0.45} L${x - s * 0.1} ${base} L${x - s * 0.06} ${base - s * 0.6} Z" fill="url(#${lava})"/>`
  );
}

function bell(c: Ctx, x: number, y: number, s: number): string {
  return (
    glow(c, x, y, s * 1.5, c.p.accent, 0.35) +
    `<path d="M${x} ${y - s * 0.7} L${x} ${y - s * 1.6}" stroke="${c.p.deep}" stroke-width="${s * 0.05}"/>` +
    `<path d="M${x - s * 0.15} ${y - s * 0.7} C${x - s * 0.4} ${y - s * 0.7} ${x - s * 0.45} ${y} ${x - s * 0.6} ${y + s * 0.15} L${x + s * 0.6} ${y + s * 0.15} C${x + s * 0.45} ${y} ${x + s * 0.4} ${y - s * 0.7} ${x + s * 0.15} ${y - s * 0.7} Z" fill="#c9a24a"/>` +
    `<path d="M${x - s * 0.1} ${y - s * 0.55} C${x - s * 0.3} ${y - s * 0.4} ${x - s * 0.33} ${y - s * 0.05} ${x - s * 0.42} ${y + s * 0.08}" stroke="#fff3c0" stroke-opacity=".6" stroke-width="${s * 0.06}" fill="none"/>` +
    `<circle cx="${x}" cy="${y + s * 0.22}" r="${s * 0.1}" fill="#8a6a2a"/>`
  );
}

function domes(c: Ctx, base: number, s: number, col: string): string {
  let g = "";
  const x0 = c.fx - (c.wide ? 0.25 : 0.4);
  for (let i = 0; i < 7; i++) {
    const x = (x0 + i * (c.wide ? 0.08 : 0.13)) * c.w;
    const w = s * (0.25 + c.r() * 0.25);
    const h = s * (0.3 + c.r() * 0.5);
    g += `<rect x="${x - w / 2}" y="${base - h}" width="${w}" height="${h}"/><path d="M${x - w * 0.5} ${base - h} Q${x - w * 0.5} ${base - h - w * 0.9} ${x} ${base - h - w * 1.1} Q${x + w * 0.5} ${base - h - w * 0.9} ${x + w * 0.5} ${base - h} Z"/>`;
    if (c.r() < 0.5) g += `<rect x="${x + w * 0.6}" y="${base - h * 1.6}" width="${w * 0.12}" height="${h * 1.6}"/>`;
  }
  return `<g fill="${col}">${g}</g>`;
}

function owl(c: Ctx, x: number, y: number, s: number): string {
  return (
    `<path d="M${x - s * 0.4} ${y + s * 0.5} C${x - s * 0.5} ${y - s * 0.1} ${x - s * 0.4} ${y - s * 0.5} ${x - s * 0.3} ${y - s * 0.6} L${x - s * 0.2} ${y - s * 0.45} L${x + s * 0.2} ${y - s * 0.45} L${x + s * 0.3} ${y - s * 0.6} C${x + s * 0.4} ${y - s * 0.5} ${x + s * 0.5} ${y - s * 0.1} ${x + s * 0.4} ${y + s * 0.5} Z" fill="#2a1f3a"/>` +
    `<circle cx="${x - s * 0.15}" cy="${y - s * 0.22}" r="${s * 0.13}" fill="${c.p.accent}"/><circle cx="${x + s * 0.15}" cy="${y - s * 0.22}" r="${s * 0.13}" fill="${c.p.accent}"/>` +
    glow(c, x - s * 0.15, y - s * 0.22, s * 0.3, c.p.accent, 0.7) +
    glow(c, x + s * 0.15, y - s * 0.22, s * 0.3, c.p.accent, 0.7) +
    `<circle cx="${x - s * 0.15}" cy="${y - s * 0.22}" r="${s * 0.05}" fill="#000"/><circle cx="${x + s * 0.15}" cy="${y - s * 0.22}" r="${s * 0.05}" fill="#000"/>` +
    `<path d="M${x - s * 0.05} ${y - s * 0.08} L${x + s * 0.05} ${y - s * 0.08} L${x} ${y + s * 0.02} Z" fill="#ffb347"/>` +
    `<path d="M${x - s * 0.9} ${y + s * 0.1} L${x - s * 0.38} ${y - s * 0.1} L${x - s * 0.38} ${y + s * 0.4} Z M${x + s * 0.9} ${y + s * 0.1} L${x + s * 0.38} ${y - s * 0.1} L${x + s * 0.38} ${y + s * 0.4} Z" fill="#2a1f3a"/>`
  );
}

function rain(c: Ctx): string {
  let s = "";
  for (let i = 0; i < 120; i++) {
    const x = c.r() * c.w;
    const y = c.r() * c.h;
    const l = c.u * (0.02 + c.r() * 0.03);
    s += `<line x1="${x}" y1="${y}" x2="${x - l * 0.25}" y2="${y + l}" stroke="#cfe0ff" stroke-opacity="${(0.15 + c.r() * 0.3).toFixed(2)}" stroke-width="${c.u * 0.002}"/>`;
  }
  return s;
}

function lightning(c: Ctx, x: number, y: number, s: number): string {
  let d = `M${x} ${y}`;
  let cx = x;
  let cy = y;
  for (let i = 0; i < 7; i++) {
    cx += (c.r() - 0.5) * s * 0.35;
    cy += s * 0.15;
    d += ` L${cx} ${cy}`;
  }
  return (
    glow(c, x, y + s * 0.4, s * 0.8, "#cfe0ff", 0.35) +
    `<path d="${d}" fill="none" stroke="#fff" stroke-width="${s * 0.025}" stroke-linejoin="round"/><path d="${d}" fill="none" stroke="#9ec5ff" stroke-width="${s * 0.07}" stroke-opacity=".35"/>`
  );
}

function embers(c: Ctx, n: number): string {
  let s = "";
  for (let i = 0; i < n; i++)
    s += `<circle cx="${c.r() * c.w}" cy="${c.r() * c.h}" r="${c.u * (0.002 + c.r() * 0.004)}" fill="${c.p.accent}" opacity="${(0.4 + c.r() * 0.6).toFixed(2)}"/>`;
  return s;
}

function vignette(c: Ctx): string {
  const g = uid(c, "vg");
  c.defs.push(
    `<radialGradient id="${g}" cx=".5" cy=".5" r=".75"><stop offset=".55" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".45"/></radialGradient>`,
  );
  return `<rect width="${c.w}" height="${c.h}" fill="url(#${g})"/>`;
}

function leaf(c: Ctx, x: number, y: number, s: number, ang: number, col: string): string {
  const rib = mix(col, "#000000", 0.3);
  let veins = "";
  for (let i = 1; i < 5; i++)
    veins += `<path d="M${s * i * 0.18} 0 l${s * 0.12} ${-s * 0.1} M${s * i * 0.18} 0 l${s * 0.12} ${s * 0.1}" stroke="${rib}" stroke-width="${s * 0.012}"/>`;
  return `<g transform="translate(${x} ${y}) rotate(${ang})"><path d="M0 0 Q${s * 0.3} ${-s * 0.28} ${s} 0 Q${s * 0.3} ${s * 0.28} 0 0 Z" fill="${col}"/><path d="M0 0 L${s * 0.95} 0" stroke="${rib}" stroke-width="${s * 0.02}"/>${veins}</g>`;
}

/** Big leaves growing in from the edges: a jungle frame. */
function leafFrame(c: Ctx, col: string, n: number): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const left = i % 2 === 0;
    const y = c.h * (0.05 + c.r() * 0.9);
    const x = left ? -c.u * 0.04 : c.w + c.u * 0.04;
    const ang = left ? -40 + c.r() * 70 : 180 + 40 - c.r() * 70;
    s += leaf(c, x, y, c.u * (0.22 + c.r() * 0.2), ang, mix(col, "#000000", c.r() * 0.35));
  }
  return s;
}

function vines(c: Ctx, n: number, col: string): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const l = c.h * (0.15 + c.r() * 0.35);
    s += `<path d="M${x} 0 q${c.u * 0.04} ${l * 0.5} 0 ${l}" fill="none" stroke="${col}" stroke-width="${c.u * 0.006}"/>`;
    for (let k = 1; k < 6; k++)
      s += `<ellipse cx="${x + Math.sin(k) * c.u * 0.015}" cy="${(l * k) / 6}" rx="${c.u * 0.012}" ry="${c.u * 0.006}" fill="${col}" transform="rotate(${k % 2 ? 30 : -30} ${x} ${(l * k) / 6})"/>`;
  }
  return s;
}

function ziggurat(c: Ctx, x: number, base: number, s: number, col: string, lit: string): string {
  let g = "";
  for (let i = 0; i < 5; i++) {
    const w = s * (1 - i * 0.17);
    const y = base - (i + 1) * s * 0.12;
    g += `<rect x="${x - w / 2}" y="${y}" width="${w}" height="${s * 0.12}" fill="${mix(col, "#000000", i * 0.04)}"/><rect x="${x - w / 2}" y="${y}" width="${w}" height="${s * 0.015}" fill="#fff" opacity=".12"/>`;
  }
  g += `<rect x="${x - s * 0.07}" y="${base - s * 0.6}" width="${s * 0.14}" height="${s * 0.6}" fill="${mix(col, "#000000", 0.2)}"/>`;
  g += `<rect x="${x - s * 0.13}" y="${base - s * 0.8}" width="${s * 0.26}" height="${s * 0.2}" fill="${col}"/><path d="M${x - s * 0.16} ${base - s * 0.8} L${x} ${base - s * 0.9} L${x + s * 0.16} ${base - s * 0.8} Z" fill="${mix(col, "#000000", 0.25)}"/>`;
  g += `<rect x="${x - s * 0.04}" y="${base - s * 0.74}" width="${s * 0.08}" height="${s * 0.14}" rx="${s * 0.04}" fill="${lit}"/>`;
  return g + glow(c, x, base - s * 0.68, s * 0.3, lit, 0.5);
}

function palm(c: Ctx, x: number, base: number, s: number, col: string, lean = 1): string {
  const tx = x + lean * s * 0.25;
  const ty = base - s;
  let g = `<path d="M${x - s * 0.03} ${base} Q${x + lean * s * 0.02} ${base - s * 0.5} ${tx} ${ty} L${tx + s * 0.03} ${ty + s * 0.02} Q${x + lean * s * 0.06} ${base - s * 0.5} ${x + s * 0.04} ${base} Z" fill="${col}"/>`;
  for (let i = 0; i < 7; i++) {
    const a = -170 + i * 28 + (c.r() - 0.5) * 10;
    g += `<g transform="translate(${tx} ${ty}) rotate(${a})"><path d="M0 0 Q${s * 0.25} ${-s * 0.12} ${s * 0.45} ${s * 0.08} Q${s * 0.22} ${-s * 0.02} 0 0 Z" fill="${col}"/></g>`;
  }
  return g;
}

function rays(c: Ctx, n: number, col: string, op = 0.18): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const w = c.u * (0.03 + c.r() * 0.08);
    const sk = c.u * (0.1 + c.r() * 0.2);
    s += `<path d="M${x} 0 L${x + w} 0 L${x + w + sk} ${c.h} L${x + sk - w} ${c.h} Z" fill="${col}" opacity="${(op * (0.4 + c.r() * 0.6)).toFixed(2)}"/>`;
  }
  return s;
}

function seaweed(c: Ctx, n: number, base: number, size: number, col: string): string {
  let s = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const hh = size * (0.5 + c.r() * 0.8);
    const k = c.u * 0.03;
    s += `<path d="M${x} ${base} q${k} ${-hh * 0.25} 0 ${-hh * 0.5} t0 ${-hh * 0.5}" fill="none" stroke="${col}" stroke-width="${c.u * (0.008 + c.r() * 0.01)}" stroke-linecap="round"/>`;
  }
  return s;
}

function coral(c: Ctx, x: number, base: number, s: number, col: string): string {
  let g = "";
  const branch = (x0: number, y0: number, len: number, ang: number, d: number) => {
    const x1 = x0 + Math.cos(ang) * len;
    const y1 = y0 + Math.sin(ang) * len;
    g += `<line x1="${x0}" y1="${y0}" x2="${x1}" y2="${y1}" stroke="${col}" stroke-width="${s * 0.05 * (d + 1) * 0.5}" stroke-linecap="round"/>`;
    if (d > 0) {
      branch(x1, y1, len * 0.7, ang - 0.4 - c.r() * 0.3, d - 1);
      branch(x1, y1, len * 0.7, ang + 0.4 + c.r() * 0.3, d - 1);
    } else g += `<circle cx="${x1}" cy="${y1}" r="${s * 0.035}" fill="${mix(col, "#ffffff", 0.4)}"/>`;
  };
  branch(x, base, s * 0.35, -Math.PI / 2, 3);
  return g;
}

function fish(c: Ctx, x: number, y: number, s: number, col: string, flip = false): string {
  const t = `translate(${x} ${y}) scale(${flip ? -s : s} ${s})`;
  return `<g transform="${t}"><path d="M-1 0 Q-0.3 -0.55 0.5 0 Q-0.3 0.55 -1 0 Z M0.4 0 L0.9 -0.35 L0.8 0 L0.9 0.35 Z" fill="${col}"/><circle cx="-0.62" cy="-0.08" r="0.07" fill="#fff"/><circle cx="-0.64" cy="-0.08" r="0.035" fill="#000"/></g>`;
}

function school(c: Ctx, n: number, cx: number, cy: number, spread: number, col: string): string {
  let s = "";
  for (let i = 0; i < n; i++)
    s += fish(c, cx + (c.r() - 0.5) * spread * 2, cy + (c.r() - 0.5) * spread, c.u * (0.012 + c.r() * 0.012), col);
  return s;
}

function submarine(c: Ctx, x: number, y: number, s: number): string {
  return (
    glow(c, x - s * 0.7, y, s * 0.6, c.p.accent, 0.35) +
    `<path d="M${x - s * 0.7} ${y} L${x - s * 1.6} ${y - s * 0.3} L${x - s * 1.6} ${y + s * 0.3} Z" fill="${c.p.accent}" opacity=".25"/>` +
    `<rect x="${x - s * 0.6}" y="${y - s * 0.22}" width="${s * 1.2}" height="${s * 0.44}" rx="${s * 0.22}" fill="#f2b134"/>` +
    `<rect x="${x - s * 0.15}" y="${y - s * 0.42}" width="${s * 0.35}" height="${s * 0.24}" rx="${s * 0.06}" fill="#e09a20"/>` +
    `<rect x="${x + s * 0.02}" y="${y - s * 0.58}" width="${s * 0.04}" height="${s * 0.18}" fill="#8a6a20"/>` +
    `<path d="M${x + s * 0.6} ${y} L${x + s * 0.8} ${y - s * 0.18} L${x + s * 0.8} ${y + s * 0.18} Z" fill="#c07a10"/>` +
    [-0.35, 0, 0.35]
      .map(
        (k) =>
          `<circle cx="${x + k * s}" cy="${y}" r="${s * 0.08}" fill="${c.p.accent}" stroke="#8a6a20" stroke-width="${s * 0.025}"/>`,
      )
      .join("")
  );
}

/** Rock walls around the edges and a lit opening: we look out from inside a cave. */
function caveMouth(c: Ctx, col: string): string {
  const n = 40;
  let d = `M0 0 L${c.w} 0 L${c.w} ${c.h} L0 ${c.h} Z `;
  const cx = c.w * c.fx;
  const cy = c.h * 0.5;
  const rx = c.w * (c.wide ? 0.36 : 0.42);
  const ry = c.h * 0.42;
  for (let i = 0; i <= n; i++) {
    const a = (i / n) * Math.PI * 2;
    const k = 1 + (c.r() - 0.5) * 0.14;
    d += `${i ? "L" : "M"}${cx + Math.cos(a) * rx * k} ${cy + Math.sin(a) * ry * k} `;
  }
  let tips = "";
  for (let i = 0; i < 9; i++) {
    const x = cx - rx * 0.8 + c.r() * rx * 1.6;
    const l = c.u * (0.05 + c.r() * 0.12);
    const top = cy - ry * Math.sqrt(Math.max(0, 1 - ((x - cx) / rx) ** 2)) - 2;
    tips += `<path d="M${x - l * 0.18} ${top} L${x} ${top + l} L${x + l * 0.18} ${top} Z"/>`;
  }
  return `<g fill="${col}"><path d="${d}Z" fill-rule="evenodd"/>${tips}</g>`;
}

function crystals(c: Ctx, x: number, base: number, s: number, col: string): string {
  let g = glow(c, x, base - s * 0.4, s * 1.2, col, 0.45);
  for (let i = 0; i < 5; i++) {
    const a = -30 + i * 15 + (c.r() - 0.5) * 8;
    const l = s * (0.5 + c.r() * 0.6) * (i === 2 ? 1.4 : 1);
    const w = s * 0.12;
    g += `<g transform="translate(${x + (i - 2) * s * 0.12} ${base}) rotate(${a})"><path d="M${-w} 0 L${-w} ${-l * 0.8} L0 ${-l} L${w} ${-l * 0.8} L${w} 0 Z" fill="${col}" opacity=".85"/><path d="M0 0 L0 ${-l} L${w} ${-l * 0.8} L${w} 0 Z" fill="#fff" opacity=".3"/></g>`;
  }
  return g;
}

function rails(c: Ctx, top: number, col: string): string {
  const vx = c.w * c.fx;
  const bw = c.w * (c.wide ? 0.5 : 0.8);
  let s = "";
  for (let i = 0; i < 12; i++) {
    const t = Math.pow(i / 11, 2);
    const y = top + t * (c.h - top);
    const hw = c.u * 0.005 + (t * bw) / 2;
    s += `<rect x="${vx - hw * 1.2}" y="${y}" width="${hw * 2.4}" height="${c.u * 0.004 + t * c.u * 0.03}" fill="${mix(col, "#000000", 0.4)}"/>`;
  }
  s += `<path d="M${vx - c.u * 0.004} ${top} L${vx - bw / 2} ${c.h} M${vx + c.u * 0.004} ${top} L${vx + bw / 2} ${c.h}" stroke="${col}" stroke-width="${c.u * 0.008}"/>`;
  return s;
}

function snowfall(c: Ctx, n: number): string {
  let s = "";
  for (let i = 0; i < n; i++)
    s += `<circle cx="${c.r() * c.w}" cy="${c.r() * c.h}" r="${c.u * (0.002 + c.r() * 0.005)}" fill="#fff" opacity="${(0.4 + c.r() * 0.6).toFixed(2)}"/>`;
  return s;
}

function snowman(c: Ctx, x: number, base: number, s: number): string {
  return (
    `<circle cx="${x}" cy="${base - s * 0.25}" r="${s * 0.25}" fill="#f4f8ff"/><circle cx="${x}" cy="${base - s * 0.62}" r="${s * 0.17}" fill="#f4f8ff"/><circle cx="${x}" cy="${base - s * 0.88}" r="${s * 0.12}" fill="#f4f8ff"/>` +
    `<path d="M${x} ${base - s * 0.87} l${s * 0.14} ${s * 0.03} l${-s * 0.14} ${s * 0.03} Z" fill="#f28a2a"/>` +
    `<rect x="${x - s * 0.12}" y="${base - s * 0.74}" width="${s * 0.24}" height="${s * 0.05}" fill="#d6455a"/>` +
    `<rect x="${x - s * 0.1}" y="${base - s * 1.12}" width="${s * 0.2}" height="${s * 0.14}" fill="#222"/><rect x="${x - s * 0.15}" y="${base - s * 0.99}" width="${s * 0.3}" height="${s * 0.03}" fill="#222"/>`
  );
}

function gear(c: Ctx, x: number, y: number, r: number, teeth: number, col: string, rot = 0): string {
  let d = "";
  for (let i = 0; i < teeth * 2; i++) {
    const a0 = (i / (teeth * 2)) * Math.PI * 2;
    const a1 = ((i + 1) / (teeth * 2)) * Math.PI * 2;
    const rr = i % 2 ? r : r * 1.18;
    d += `${i ? "L" : "M"}${x + Math.cos(a0) * rr} ${y + Math.sin(a0) * rr} L${x + Math.cos(a1) * rr} ${y + Math.sin(a1) * rr} `;
  }
  return `<g transform="rotate(${rot} ${x} ${y})"><path d="${d}Z M${x + r * 0.35} ${y} A${r * 0.35} ${r * 0.35} 0 1 0 ${x - r * 0.35} ${y} A${r * 0.35} ${r * 0.35} 0 1 0 ${x + r * 0.35} ${y} Z" fill="${col}" fill-rule="evenodd"/><circle cx="${x}" cy="${y}" r="${r * 0.82}" fill="none" stroke="#000" stroke-opacity=".18" stroke-width="${r * 0.08}"/></g>`;
}

function smoke(c: Ctx, x: number, y: number, s: number, col: string, drift = 1): string {
  let g = "";
  for (let i = 0; i < 8; i++)
    g += `<circle cx="${x + drift * i * s * 0.22 + (c.r() - 0.5) * s * 0.1}" cy="${y - i * s * 0.18}" r="${s * (0.12 + i * 0.05)}" fill="${col}" opacity="${(0.7 - i * 0.07).toFixed(2)}"/>`;
  return g;
}

function factory(c: Ctx, base: number, col: string, lit: string): string {
  let g = "";
  let x = -c.u * 0.05;
  while (x < c.w) {
    const bw = c.u * (0.12 + c.r() * 0.12);
    const bh = c.u * (0.1 + c.r() * 0.14);
    g += `<rect x="${x}" y="${base - bh}" width="${bw}" height="${bh}" fill="${col}"/>`;
    for (let k = 0; k < 3; k++)
      g += `<path d="M${x + (k * bw) / 3} ${base - bh} l${bw / 3} ${-c.u * 0.035} l0 ${c.u * 0.035} Z" fill="${col}"/>`;
    for (let k = 0; k < 4; k++)
      if (c.r() < 0.7)
        g += `<rect x="${x + bw * (0.1 + k * 0.22)}" y="${base - bh * 0.6}" width="${bw * 0.12}" height="${bh * 0.25}" fill="${lit}" opacity=".85"/>`;
    if (c.r() < 0.5) {
      const cx = x + bw * (0.2 + c.r() * 0.6);
      const ch = c.u * (0.15 + c.r() * 0.15);
      g += `<rect x="${cx}" y="${base - bh - ch}" width="${c.u * 0.03}" height="${ch}" fill="${col}"/><rect x="${cx - c.u * 0.005}" y="${base - bh - ch}" width="${c.u * 0.04}" height="${c.u * 0.012}" fill="${mix(col, "#000000", 0.3)}"/>`;
      g += smoke(c, cx + c.u * 0.015, base - bh - ch - c.u * 0.03, c.u * 0.12, mix(c.p.far, c.p.bottom, 0.4));
    }
    x += bw;
  }
  return g;
}

function pipes(c: Ctx, y: number, col: string): string {
  let g = "";
  for (let i = 0; i < 3; i++) {
    const yy = y + i * c.u * 0.035;
    g += `<rect x="0" y="${yy}" width="${c.w}" height="${c.u * 0.02}" fill="${mix(col, "#ffffff", i * 0.08)}"/>`;
    for (let x = c.r() * c.u * 0.1; x < c.w; x += c.u * (0.12 + c.r() * 0.1))
      g += `<rect x="${x}" y="${yy - c.u * 0.006}" width="${c.u * 0.02}" height="${c.u * 0.032}" rx="${c.u * 0.004}" fill="${mix(col, "#000000", 0.3)}"/>`;
  }
  return g;
}

function ferrisWheel(c: Ctx, x: number, base: number, r: number, col: string): string {
  const cy = base - r * 1.15;
  let g = `<path d="M${x - r * 0.5} ${base} L${x} ${cy} L${x + r * 0.5} ${base}" fill="none" stroke="${col}" stroke-width="${r * 0.05}"/>`;
  g += `<circle cx="${x}" cy="${cy}" r="${r}" fill="none" stroke="${col}" stroke-width="${r * 0.04}"/><circle cx="${x}" cy="${cy}" r="${r * 0.9}" fill="none" stroke="${col}" stroke-width="${r * 0.015}"/>`;
  const cols = ["#ef476f", "#ffd166", "#06d6a0", "#118ab2"];
  for (let i = 0; i < 12; i++) {
    const a = (i / 12) * Math.PI * 2;
    const px = x + Math.cos(a) * r;
    const py = cy + Math.sin(a) * r;
    g += `<line x1="${x}" y1="${cy}" x2="${px}" y2="${py}" stroke="${col}" stroke-width="${r * 0.012}"/>`;
    g += `<rect x="${px - r * 0.07}" y="${py}" width="${r * 0.14}" height="${r * 0.12}" rx="${r * 0.03}" fill="${cols[i % 4]}"/>`;
    g += `<circle cx="${px}" cy="${py}" r="${r * 0.02}" fill="${c.p.accent}"/>`;
  }
  return g + `<circle cx="${x}" cy="${cy}" r="${r * 0.08}" fill="${col}"/>`;
}

function tent(c: Ctx, x: number, base: number, s: number, a: string, b: string): string {
  let g = "";
  const n = 8;
  for (let i = 0; i < n; i++) {
    const x0 = x - s * 0.5 + (i * s) / n;
    const x1 = x0 + s / n;
    g += `<path d="M${x} ${base - s * 0.85} L${x0} ${base - s * 0.35} L${x1} ${base - s * 0.35} Z" fill="${i % 2 ? a : b}"/>`;
    g += `<rect x="${x0}" y="${base - s * 0.35}" width="${s / n}" height="${s * 0.35}" fill="${i % 2 ? b : a}"/>`;
  }
  g += `<path d="M${x - s * 0.08} ${base} L${x} ${base - s * 0.25} L${x + s * 0.08} ${base} Z" fill="#1a0a10"/>`;
  g += `<path d="M${x} ${base - s * 0.85} l0 ${-s * 0.12} l${s * 0.1} ${s * 0.04} l${-s * 0.1} ${s * 0.04}" fill="${a}" stroke="${a}" stroke-width="${s * 0.01}"/>`;
  return g;
}

function stringLights(c: Ctx, y: number, sag: number, col: string): string {
  let g = `<path d="M0 ${y} Q${c.w * 0.5} ${y + sag * 2} ${c.w} ${y}" fill="none" stroke="#000" stroke-opacity=".5" stroke-width="${c.u * 0.003}"/>`;
  const cols = [col, "#ff6a8a", "#6ae0ff", "#9aff6a"];
  for (let i = 1; i < 24; i++) {
    const t = i / 24;
    const yy = (1 - t) * (1 - t) * y + 2 * t * (1 - t) * (y + sag * 2) + t * t * y;
    g +=
      glow(c, t * c.w, yy + c.u * 0.01, c.u * 0.02, cols[i % 4], 0.6) +
      `<circle cx="${t * c.w}" cy="${yy + c.u * 0.01}" r="${c.u * 0.006}" fill="${cols[i % 4]}"/>`;
  }
  return g;
}

function fireworks(c: Ctx, n: number): string {
  let g = "";
  const cols = ["#ffd166", "#ef476f", "#6ae0ff", "#b77aff"];
  for (let i = 0; i < n; i++) {
    const x = c.w * (0.15 + c.r() * 0.7);
    const y = c.h * (0.12 + c.r() * 0.25);
    const r = c.u * (0.06 + c.r() * 0.08);
    const col = cols[i % 4];
    g += glow(c, x, y, r * 1.2, col, 0.3);
    for (let k = 0; k < 16; k++) {
      const a = (k / 16) * Math.PI * 2;
      g += `<line x1="${x + Math.cos(a) * r * 0.3}" y1="${y + Math.sin(a) * r * 0.3}" x2="${x + Math.cos(a) * r}" y2="${y + Math.sin(a) * r}" stroke="${col}" stroke-width="${c.u * 0.004}" stroke-linecap="round"/>`;
    }
  }
  return g;
}

function viaduct(c: Ctx, top: number, col: string): string {
  const aw = c.u * 0.16;
  let g = `<rect x="0" y="${top}" width="${c.w}" height="${c.u * 0.035}" fill="${mix(col, "#000000", 0.2)}"/>`;
  let arches = `M0 ${top + c.u * 0.03} L${c.w} ${top + c.u * 0.03} L${c.w} ${c.h} L0 ${c.h} Z`;
  for (let x = -aw * 0.3; x < c.w; x += aw)
    arches += ` M${x + aw * 0.12} ${c.h} L${x + aw * 0.12} ${top + aw * 0.55} A${aw * 0.38} ${aw * 0.38} 0 0 1 ${x + aw * 0.88} ${top + aw * 0.55} L${x + aw * 0.88} ${c.h} Z`;
  g += `<path d="${arches}" fill="${col}" fill-rule="evenodd"/>`;
  return g;
}

function locomotive(c: Ctx, x: number, base: number, s: number, body: string, flip = false): string {
  const t = flip ? `translate(${x * 2} 0) scale(-1 1)` : "";
  const wheel = (wx: number, r: number) =>
    `<circle cx="${wx}" cy="${base - r}" r="${r}" fill="#1a1a1a"/><circle cx="${wx}" cy="${base - r}" r="${r * 0.6}" fill="none" stroke="#c8323a" stroke-width="${r * 0.18}"/>`;
  let g = `<g transform="${t}">`;
  for (let k = 1; k <= 3; k++) {
    const cx = x - s * (0.5 + k * 0.75);
    g += `<rect x="${cx - s * 0.33}" y="${base - s * 0.48}" width="${s * 0.66}" height="${s * 0.36}" rx="${s * 0.03}" fill="${mix(body, "#ffffff", 0.15)}"/><rect x="${cx - s * 0.36}" y="${base - s * 0.53}" width="${s * 0.72}" height="${s * 0.06}" rx="${s * 0.02}" fill="${mix(body, "#000000", 0.35)}"/>`;
    for (let w = 0; w < 3; w++)
      g += `<rect x="${cx - s * 0.26 + w * s * 0.19}" y="${base - s * 0.42}" width="${s * 0.12}" height="${s * 0.1}" fill="${c.p.accent}" opacity=".9"/>`;
    g += wheel(cx - s * 0.2, s * 0.07) + wheel(cx + s * 0.2, s * 0.07);
  }
  g += `<rect x="${x - s * 0.55}" y="${base - s * 0.72}" width="${s * 0.35}" height="${s * 0.55}" fill="${mix(body, "#000000", 0.2)}"/><rect x="${x - s * 0.6}" y="${base - s * 0.76}" width="${s * 0.45}" height="${s * 0.06}" fill="${mix(body, "#000000", 0.45)}"/><rect x="${x - s * 0.48}" y="${base - s * 0.64}" width="${s * 0.2}" height="${s * 0.14}" fill="${c.p.accent}"/>`;
  g += `<rect x="${x - s * 0.22}" y="${base - s * 0.5}" width="${s * 0.72}" height="${s * 0.3}" rx="${s * 0.14}" fill="${body}"/>`;
  g += `<rect x="${x + s * 0.24}" y="${base - s * 0.75}" width="${s * 0.09}" height="${s * 0.27}" fill="#1a1a1a"/><rect x="${x + s * 0.21}" y="${base - s * 0.78}" width="${s * 0.15}" height="${s * 0.05}" fill="#1a1a1a"/>`;
  g += `<circle cx="${x}" cy="${base - s * 0.52}" r="${s * 0.05}" fill="#d0a040"/>`;
  g += `<path d="M${x + s * 0.5} ${base - s * 0.2} L${x + s * 0.68} ${base - s * 0.02} L${x + s * 0.5} ${base - s * 0.02} Z" fill="#3a3a3a"/>`;
  g += `<rect x="${x - s * 0.6}" y="${base - s * 0.2}" width="${s * 1.15}" height="${s * 0.06}" fill="#2a2a2a"/>`;
  g +=
    wheel(x - s * 0.4, s * 0.12) +
    wheel(x - s * 0.1, s * 0.14) +
    wheel(x + s * 0.2, s * 0.14) +
    wheel(x + s * 0.42, s * 0.08);
  g += glow(c, x + s * 0.52, base - s * 0.4, s * 0.25, c.p.accent, 0.6);
  return (
    g +
    "</g>" +
    smoke(c, flip ? 2 * x - x - s * 0.28 : x + s * 0.28, base - s * 0.85, s * 0.35, "#f4f0ea", flip ? 1 : -1)
  );
}

function deadTree(c: Ctx, x: number, base: number, s: number, col: string): string {
  let g = "";
  const grow = (x0: number, y0: number, len: number, ang: number, wd: number, d: number) => {
    const x1 = x0 + Math.cos(ang) * len;
    const y1 = y0 + Math.sin(ang) * len;
    g += `<path d="M${x0} ${y0} Q${(x0 + x1) / 2 + (c.r() - 0.5) * len * 0.4} ${(y0 + y1) / 2} ${x1} ${y1}" stroke="${col}" stroke-width="${wd}" stroke-linecap="round" fill="none"/>`;
    if (d > 0) {
      grow(x1, y1, len * 0.72, ang - 0.35 - c.r() * 0.4, wd * 0.62, d - 1);
      grow(x1, y1, len * 0.68, ang + 0.3 + c.r() * 0.45, wd * 0.6, d - 1);
    }
  };
  grow(x, base, s * 0.38, -Math.PI / 2 + (c.r() - 0.5) * 0.3, s * 0.07, 5);
  return g;
}

function mansion(c: Ctx, x: number, base: number, s: number, col: string, lit: string): string {
  let g = `<g fill="${col}" transform="rotate(-2 ${x} ${base})">`;
  g += `<rect x="${x - s * 0.4}" y="${base - s * 0.45}" width="${s * 0.8}" height="${s * 0.45}"/>`;
  g += `<path d="M${x - s * 0.46} ${base - s * 0.45} L${x - s * 0.1} ${base - s * 0.75} L${x + s * 0.3} ${base - s * 0.45} Z"/>`;
  g += `<rect x="${x + s * 0.18}" y="${base - s * 0.85}" width="${s * 0.18}" height="${s * 0.5}"/><path d="M${x + s * 0.14} ${base - s * 0.85} L${x + s * 0.27} ${base - s * 1.08} L${x + s * 0.4} ${base - s * 0.85} Z"/>`;
  g += `<rect x="${x - s * 0.3}" y="${base - s * 0.9}" width="${s * 0.04}" height="${s * 0.25}"/>`;
  g += "</g>";
  const win = [
    [-0.3, -0.35],
    [-0.12, -0.35],
    [0.06, -0.35],
    [0.23, -0.7],
    [-0.2, -0.18],
    [0.2, -0.18],
  ];
  for (const [wx, wy] of win)
    if (c.r() < 0.75)
      g += `<rect x="${x + wx * s}" y="${base + wy * s}" width="${s * 0.07}" height="${s * 0.1}" fill="${lit}"/>`;
  return g + glow(c, x, base - s * 0.4, s * 0.6, lit, 0.15);
}

function fog(c: Ctx, y: number, n: number, col: string): string {
  let g = "";
  for (let i = 0; i < n; i++)
    g += `<ellipse cx="${c.r() * c.w}" cy="${y + (c.r() - 0.5) * c.u * 0.1}" rx="${c.u * (0.25 + c.r() * 0.3)}" ry="${c.u * (0.03 + c.r() * 0.03)}" fill="${col}" opacity="${(0.12 + c.r() * 0.18).toFixed(2)}"/>`;
  return g;
}

function fireflies(c: Ctx, n: number, y0: number, y1: number): string {
  let g = "";
  for (let i = 0; i < n; i++) {
    const x = c.r() * c.w;
    const y = y0 + c.r() * (y1 - y0);
    g +=
      glow(c, x, y, c.u * 0.02, c.p.accent, 0.7) +
      `<circle cx="${x}" cy="${y}" r="${c.u * 0.004}" fill="${c.p.accent}"/>`;
  }
  return g;
}

function craters(c: Ctx, top: number, n: number, col: string): string {
  let g = "";
  for (let i = 0; i < n; i++) {
    const y = top + Math.pow(c.r(), 0.8) * (c.h - top);
    const k = (y - top) / (c.h - top);
    const rx = c.u * (0.02 + c.r() * 0.05) * (0.4 + k * 1.6);
    g += `<ellipse cx="${c.r() * c.w}" cy="${y}" rx="${rx}" ry="${rx * 0.3}" fill="${mix(col, "#000000", 0.25)}"/>`;
  }
  return g;
}

function baseDome(c: Ctx, x: number, base: number, r: number, col: string): string {
  let g = `<path d="M${x - r} ${base} A${r} ${r * 0.85} 0 0 1 ${x + r} ${base} Z" fill="${col}"/>`;
  g += `<path d="M${x - r * 0.7} ${base - r * 0.55} A${r * 0.9} ${r * 0.8} 0 0 1 ${x - r * 0.1} ${base - r * 0.82}" stroke="#fff" stroke-opacity=".35" stroke-width="${r * 0.05}" fill="none"/>`;
  for (let i = -2; i <= 2; i++)
    g += `<rect x="${x + i * r * 0.28 - r * 0.07}" y="${base - r * 0.32}" width="${r * 0.14}" height="${r * 0.1}" rx="${r * 0.03}" fill="${c.p.accent}"/>`;
  return g + glow(c, x, base - r * 0.3, r * 1.1, c.p.accent, 0.12);
}

function dish(c: Ctx, x: number, base: number, s: number, col: string): string {
  return `<rect x="${x - s * 0.03}" y="${base - s * 0.6}" width="${s * 0.06}" height="${s * 0.6}" fill="${col}"/><g transform="rotate(-30 ${x} ${base - s * 0.7})"><path d="M${x - s * 0.35} ${base - s * 0.7} A${s * 0.35} ${s * 0.2} 0 0 0 ${x + s * 0.35} ${base - s * 0.7} Z" fill="${mix(col, "#ffffff", 0.3)}"/><line x1="${x}" y1="${base - s * 0.62}" x2="${x}" y2="${base - s * 0.95}" stroke="${col}" stroke-width="${s * 0.02}"/><circle cx="${x}" cy="${base - s * 0.95}" r="${s * 0.03}" fill="${c.p.accent}"/></g>`;
}

function rover(c: Ctx, x: number, base: number, s: number): string {
  let g = `<rect x="${x - s * 0.5}" y="${base - s * 0.42}" width="${s}" height="${s * 0.2}" rx="${s * 0.04}" fill="#e8e4dc"/><rect x="${x - s * 0.1}" y="${base - s * 0.6}" width="${s * 0.04}" height="${s * 0.2}" fill="#9a9a9a"/><rect x="${x - s * 0.22}" y="${base - s * 0.66}" width="${s * 0.25}" height="${s * 0.08}" fill="#3a6ad0"/>`;
  for (const k of [-0.38, 0, 0.38])
    g += `<circle cx="${x + k * s}" cy="${base - s * 0.12}" r="${s * 0.12}" fill="#2a2a2a"/><circle cx="${x + k * s}" cy="${base - s * 0.12}" r="${s * 0.05}" fill="#8a8a8a"/>`;
  return g + `<circle cx="${x + s * 0.45}" cy="${base - s * 0.36}" r="${s * 0.04}" fill="${c.p.accent}"/>`;
}

function fields(c: Ctx, top: number, a: string, b: string): string {
  const vx = c.w * c.fx;
  let g = `<rect x="0" y="${top}" width="${c.w}" height="${c.h - top}" fill="${a}"/>`;
  for (let i = -14; i <= 14; i += 2) {
    const x0 = vx + i * c.w * 0.09;
    const x1 = vx + (i + 1) * c.w * 0.09;
    g += `<path d="M${vx + i * c.u * 0.01} ${top} L${vx + (i + 1) * c.u * 0.01} ${top} L${x1} ${c.h} L${x0} ${c.h} Z" fill="${b}"/>`;
  }
  return g;
}

function barn(c: Ctx, x: number, base: number, s: number): string {
  return (
    `<rect x="${x - s * 0.4}" y="${base - s * 0.5}" width="${s * 0.8}" height="${s * 0.5}" fill="#b0302a"/>` +
    `<path d="M${x - s * 0.46} ${base - s * 0.48} L${x - s * 0.3} ${base - s * 0.78} L${x + s * 0.3} ${base - s * 0.78} L${x + s * 0.46} ${base - s * 0.48} Z" fill="#5a1f1a"/>` +
    `<rect x="${x - s * 0.15}" y="${base - s * 0.32}" width="${s * 0.3}" height="${s * 0.32}" fill="#f4efe6"/><path d="M${x - s * 0.15} ${base - s * 0.32} L${x + s * 0.15} ${base} M${x + s * 0.15} ${base - s * 0.32} L${x - s * 0.15} ${base}" stroke="#b0302a" stroke-width="${s * 0.03}"/>` +
    `<rect x="${x - s * 0.07}" y="${base - s * 0.64}" width="${s * 0.14}" height="${s * 0.1}" fill="#f4efe6"/>` +
    `<rect x="${x + s * 0.48}" y="${base - s * 0.9}" width="${s * 0.22}" height="${s * 0.9}" rx="${s * 0.11}" fill="#c8c8d0"/><path d="M${x + s * 0.48} ${base - s * 0.8} A${s * 0.11} ${s * 0.11} 0 0 1 ${x + s * 0.7} ${base - s * 0.8}" fill="#8a8a9a"/>`
  );
}

function windmill(c: Ctx, x: number, base: number, s: number, col: string): string {
  const hub = base - s;
  let g = `<path d="M${x - s * 0.12} ${base} L${x - s * 0.06} ${hub} L${x + s * 0.06} ${hub} L${x + s * 0.12} ${base} Z" fill="${col}"/>`;
  const a0 = c.r() * 90;
  for (let i = 0; i < 4; i++)
    g += `<g transform="rotate(${a0 + i * 90} ${x} ${hub})"><rect x="${x - s * 0.01}" y="${hub - s * 0.55}" width="${s * 0.02}" height="${s * 0.55}" fill="${col}"/><rect x="${x + s * 0.01}" y="${hub - s * 0.52}" width="${s * 0.1}" height="${s * 0.4}" fill="#f4efe6" opacity=".9"/></g>`;
  return g + `<circle cx="${x}" cy="${hub}" r="${s * 0.04}" fill="${col}"/>`;
}

function hay(c: Ctx, x: number, base: number, s: number): string {
  return `<ellipse cx="${x}" cy="${base - s * 0.35}" rx="${s * 0.45}" ry="${s * 0.35}" fill="#e8c050"/><ellipse cx="${x - s * 0.25}" cy="${base - s * 0.35}" rx="${s * 0.18}" ry="${s * 0.3}" fill="#d0a030"/><path d="M${x - s * 0.3} ${base - s * 0.5} q${s * 0.08} ${s * 0.15} 0 ${s * 0.3}" stroke="#b08020" fill="none" stroke-width="${s * 0.03}"/>`;
}

function mesa(c: Ctx, x: number, base: number, w: number, h: number, col: string): string {
  return `<path d="M${x - w * 0.6} ${base} L${x - w * 0.45} ${base - h * 0.85} L${x - w * 0.4} ${base - h} L${x + w * 0.38} ${base - h} L${x + w * 0.45} ${base - h * 0.8} L${x + w * 0.6} ${base} Z" fill="${col}"/><path d="M${x - w * 0.4} ${base - h} L${x + w * 0.38} ${base - h} L${x + w * 0.36} ${base - h * 0.9} L${x - w * 0.38} ${base - h * 0.9} Z" fill="#fff" opacity=".12"/>`;
}

function cactus(c: Ctx, x: number, base: number, s: number, col: string): string {
  return `<g fill="${col}"><rect x="${x - s * 0.08}" y="${base - s}" width="${s * 0.16}" height="${s}" rx="${s * 0.08}"/><rect x="${x - s * 0.32}" y="${base - s * 0.62}" width="${s * 0.12}" height="${s * 0.3}" rx="${s * 0.06}"/><rect x="${x - s * 0.32}" y="${base - s * 0.38}" width="${s * 0.3}" height="${s * 0.1}" rx="${s * 0.05}"/><rect x="${x + s * 0.2}" y="${base - s * 0.8}" width="${s * 0.12}" height="${s * 0.34}" rx="${s * 0.06}"/><rect x="${x}" y="${base - s * 0.52}" width="${s * 0.3}" height="${s * 0.1}" rx="${s * 0.05}"/></g>`;
}

function wave(c: Ctx, x: number, base: number, s: number, col: string): string {
  const foam = mix(col, "#ffffff", 0.75);
  return (
    `<path d="M${x - s * 1.6} ${base} C${x - s * 0.8} ${base - s * 0.2} ${x - s * 0.4} ${base - s * 1.1} ${x + s * 0.2} ${base - s * 1.05} C${x + s * 0.65} ${base - s * 1.0} ${x + s * 0.7} ${base - s * 0.6} ${x + s * 0.4} ${base - s * 0.55} C${x + s * 0.2} ${base - s * 0.55} ${x + s * 0.2} ${base - s * 0.75} ${x + s * 0.35} ${base - s * 0.78} C${x + s * 0.1} ${base - s * 0.85} ${x - s * 0.05} ${base - s * 0.5} ${x + s * 0.3} ${base - s * 0.3} C${x + s * 0.8} ${base} ${x + s * 1.4} ${base} ${x + s * 2} ${base} L${x + s * 2} ${c.h} L${x - s * 1.6} ${c.h} Z" fill="${col}"/>` +
    `<path d="M${x - s * 1.6} ${base} C${x - s * 0.8} ${base - s * 0.2} ${x - s * 0.4} ${base - s * 1.1} ${x + s * 0.2} ${base - s * 1.05} C${x + s * 0.65} ${base - s * 1.0} ${x + s * 0.7} ${base - s * 0.6} ${x + s * 0.4} ${base - s * 0.55}" stroke="${foam}" stroke-width="${s * 0.05}" fill="none" stroke-linecap="round"/>`
  );
}

function airship(c: Ctx, x: number, y: number, s: number, col: string): string {
  return (
    `<ellipse cx="${x}" cy="${y}" rx="${s}" ry="${s * 0.32}" fill="${col}"/>` +
    `<ellipse cx="${x - s * 0.15}" cy="${y - s * 0.1}" rx="${s * 0.7}" ry="${s * 0.12}" fill="#fff" opacity=".2"/>` +
    [-0.5, -0.1, 0.3]
      .map(
        (k) =>
          `<path d="M${x + k * s} ${y - s * 0.31} Q${x + (k + 0.08) * s} ${y} ${x + k * s} ${y + s * 0.31}" stroke="#000" stroke-opacity=".18" stroke-width="${s * 0.02}" fill="none"/>`,
      )
      .join("") +
    `<path d="M${x + s * 0.85} ${y} L${x + s * 1.15} ${y - s * 0.35} L${x + s * 1.1} ${y} L${x + s * 1.15} ${y + s * 0.35} Z" fill="${mix(col, "#000000", 0.3)}"/>` +
    `<path d="M${x - s * 0.3} ${y + s * 0.3} L${x - s * 0.25} ${y + s * 0.45} M${x + s * 0.3} ${y + s * 0.3} L${x + s * 0.25} ${y + s * 0.45}" stroke="#3a2a1a" stroke-width="${s * 0.015}"/>` +
    `<rect x="${x - s * 0.35}" y="${y + s * 0.42}" width="${s * 0.7}" height="${s * 0.15}" rx="${s * 0.04}" fill="#6a4a2a"/>` +
    [-0.22, 0, 0.22]
      .map(
        (k) =>
          `<rect x="${x + k * s - s * 0.04}" y="${y + s * 0.46}" width="${s * 0.08}" height="${s * 0.06}" fill="${c.p.accent}"/>`,
      )
      .join("") +
    `<g transform="rotate(${c.r() * 40} ${x + s * 1.2} ${y})"><rect x="${x + s * 1.18}" y="${y - s * 0.12}" width="${s * 0.03}" height="${s * 0.24}" fill="#555"/></g>`
  );
}

function rooftops(c: Ctx, base: number, col: string, lit: string): string {
  let g = "";
  let x = -c.u * 0.03;
  while (x < c.w) {
    const bw = c.u * (0.1 + c.r() * 0.1);
    const bh = c.u * (0.08 + c.r() * 0.12);
    const peak = c.r() < 0.6;
    g += `<rect x="${x}" y="${base - bh}" width="${bw}" height="${bh + c.h}" fill="${col}"/>`;
    if (peak)
      g += `<path d="M${x - bw * 0.05} ${base - bh} L${x + bw / 2} ${base - bh - bw * 0.45} L${x + bw * 1.05} ${base - bh} Z" fill="${col}"/>`;
    if (c.r() < 0.7)
      g += `<rect x="${x + bw * 0.7}" y="${base - bh - bw * (peak ? 0.5 : 0.25)}" width="${bw * 0.14}" height="${bw * 0.35}" fill="${col}"/>`;
    for (let k = 0; k < 2; k++)
      if (c.r() < 0.55)
        g += `<rect x="${x + bw * (0.2 + k * 0.38)}" y="${base - bh * 0.6}" width="${bw * 0.18}" height="${bw * 0.22}" fill="${lit}"/>`;
    x += bw + c.u * 0.01;
  }
  return g;
}

// ---- close-up characters -------------------------------------------------------------------

/**
 * A character's bust, drawn in a box of 100 units (bottom centre at 0,0, head around y = -70),
 * flat colours with a rim of the scene's light on its right edge, like the airbrushed boxes.
 */
function starBust(c: Ctx, kind: Star, x: number, base: number, s: number): string {
  const p = c.p;
  const body = mix(p.deep, "#000000", 0.25);
  const mid = mix(p.deep, p.far, 0.35);
  const acc = p.accent;
  const glowAt = (gx: number, gy: number, r: number, col = acc) => glow(c, gx, gy, r, col, 0.8);
  const parts: [string, string][] = [];
  const add = (d: string, fill: string) => parts.push([d, fill]);
  let extra = "";
  const shoulders = "M-62 0 C-62 -26 -50 -40 -28 -42 L28 -42 C50 -40 62 -26 62 0 Z";
  switch (kind) {
    case "knight":
      add("M-72 0 L-52 -52 L52 -52 L72 0 Z", "#7a1f2a");
      add("M34 -128 L40 -128 L40 -36 L34 -36 Z", "#cfd6e0");
      add("M24 -46 L50 -46 L50 -40 L24 -40 Z", "#d0a040");
      add(shoulders, body);
      add("M-68 -16 C-68 -42 -46 -52 -26 -46 C-34 -32 -42 -22 -68 -16 Z", mid);
      add("M68 -16 C68 -42 46 -52 26 -46 C34 -32 42 -22 68 -16 Z", mid);
      add("M-24 -40 L-24 -80 C-24 -100 24 -100 24 -80 L24 -40 Z", mix(mid, "#9aa6b8", 0.5));
      add("M2 -96 C12 -110 34 -112 46 -102 C32 -104 18 -100 8 -90 Z", "#d6455a");
      add("M-18 -74 L18 -74 L18 -68 L-18 -68 Z", acc);
      add("M-2 -68 L2 -68 L2 -50 L-2 -50 Z", mix(acc, "#000000", 0.3));
      extra += glowAt(0, -71, 16);
      break;
    case "wizard":
      add(shoulders, body);
      add("M-50 -124 L-45 -124 L-45 0 L-50 0 Z", "#6a4a2a");
      add("M-16 -52 L16 -52 L0 -10 Z", "#e8e4dc");
      add("M-16 -58 A16 16 0 1 1 16 -58 L16 -50 L-16 -50 Z", "#0a0a12");
      add("M-34 -70 A34 7 0 1 0 34 -70 A34 7 0 1 0 -34 -70 Z", body);
      add("M-22 -72 C-14 -100 -4 -124 26 -140 C10 -116 12 -96 22 -72 Z", mix(body, p.far, 0.25));
      add("M-21 -80 L21 -80 L21 -74 L-21 -74 Z", acc);
      add("M-9 -62 A3 3 0 1 1 -3 -62 A3 3 0 1 1 -9 -62 Z M3 -62 A3 3 0 1 1 9 -62 A3 3 0 1 1 3 -62 Z", acc);
      extra += glowAt(-47.5, -130, 26) + `<circle cx="-47.5" cy="-130" r="9" fill="${mix(acc, "#ffffff", 0.4)}"/>`;
      break;
    case "robot":
      add("M-64 0 L-60 -34 L-36 -42 L36 -42 L60 -34 L64 0 Z", body);
      add("M-8 -52 L8 -52 L8 -40 L-8 -40 Z", mid);
      add(
        "M-30 -96 L30 -96 Q34 -96 34 -90 L34 -54 Q34 -50 30 -50 L-30 -50 Q-34 -50 -34 -54 L-34 -90 Q-34 -96 -30 -96 Z",
        mix(mid, "#9aa6b8", 0.35),
      );
      add("M-1.5 -110 L1.5 -110 L1.5 -96 L-1.5 -96 Z", mid);
      add("M-24 -84 L24 -84 L24 -64 L-24 -64 Z", "#0a0a12");
      add("M-18 -60 L18 -60 L18 -56 L-18 -56 Z", mid);
      add("M-6 -24 A6 6 0 1 1 6 -24 A6 6 0 1 1 -6 -24 Z", acc);
      extra +=
        glowAt(-11, -74, 14) +
        glowAt(11, -74, 14) +
        glowAt(0, -112, 10) +
        `<circle cx="-11" cy="-74" r="6" fill="${acc}"/><circle cx="11" cy="-74" r="6" fill="${acc}"/><circle cx="0" cy="-112" r="4" fill="${acc}"/>`;
      break;
    case "fox": {
      const o = "#e8742a";
      const w = "#fff4e8";
      add("M-62 0 C-62 -26 -50 -40 -28 -42 L28 -42 C50 -40 62 -26 62 0 Z", mix(o, "#000000", 0.25));
      add("M-30 -46 L30 -46 L34 -34 L-34 -34 Z", acc === "#ffffff" ? "#3a86ff" : mix(acc, "#d6455a", 0.4));
      add("M-28 -74 L-36 -112 L-10 -88 Z M28 -74 L36 -112 L10 -88 Z", o);
      add("M-25 -80 L-31 -103 L-15 -88 Z M25 -80 L31 -103 L15 -88 Z", "#2a1a14");
      add("M-32 -58 C-32 -80 -18 -92 0 -92 C18 -92 32 -80 32 -58 L0 -38 Z", o);
      add("M-32 -60 L0 -38 L-10 -58 Z M32 -60 L0 -38 L10 -58 Z", w);
      add("M-6 -54 L6 -54 L0 -38 Z", w);
      add("M-3.5 -42 A3.5 3 0 1 1 3.5 -42 A3.5 3 0 1 1 -3.5 -42 Z", "#2a1a14");
      add("M-15 -68 A4 5 0 1 1 -7 -68 A4 5 0 1 1 -15 -68 Z M7 -68 A4 5 0 1 1 15 -68 A4 5 0 1 1 7 -68 Z", "#2a1a14");
      add(
        "M-12 -70 A1.4 1.4 0 1 1 -9.2 -70 A1.4 1.4 0 1 1 -12 -70 Z M10 -70 A1.4 1.4 0 1 1 12.8 -70 A1.4 1.4 0 1 1 10 -70 Z",
        "#ffffff",
      );
      break;
    }
    case "astronaut": {
      const suit = "#e8ecf2";
      add("M-64 0 C-64 -28 -50 -42 -26 -44 L26 -44 C50 -42 64 -28 64 0 Z", suit);
      add("M-64 0 C-64 -28 -50 -42 -26 -44 L-20 -44 C-40 -36 -50 -22 -50 0 Z", "#b0b8c8");
      add("M-26 -46 L26 -46 L26 -38 L-26 -38 Z", "#9aa6b8");
      add("M30 -26 A8 8 0 1 1 46 -26 A8 8 0 1 1 30 -26 Z", acc);
      add("M-32 -70 A32 32 0 1 1 32 -70 A32 32 0 1 1 -32 -70 Z", "#f4f6fa");
      add("M-23 -68 C-23 -86 23 -86 23 -68 C23 -52 -23 -52 -23 -68 Z", mix(p.deep, "#000000", 0.4));
      add("M-16 -78 C-8 -84 6 -84 14 -80 C6 -80 -6 -78 -14 -72 Z", "#ffffff");
      extra += glowAt(6, -64, 18, acc);
      break;
    }
    case "ninja":
      add("M8 -76 C30 -84 56 -74 80 -92 C66 -66 40 -66 10 -66 Z", "#d6455a");
      add("M8 -72 C28 -72 50 -60 70 -66 C56 -52 34 -58 8 -64 Z", mix("#d6455a", "#000000", 0.25));
      add("M-46 -6 L-40 -14 L30 -118 L36 -112 Z", "#1a1a1a");
      add("M18 -96 L30 -104 L34 -98 L22 -90 Z", "#d0a040");
      add(shoulders, body);
      add("M-26 -64 A26 26 0 1 1 26 -64 L26 -46 L-26 -46 Z", mix(body, mid, 0.3));
      add("M-26 -76 L26 -76 L26 -64 L-26 -64 Z", "#e0b090");
      add("M-16 -72 L-6 -70 L-8 -67 L-16 -68 Z M16 -72 L6 -70 L8 -67 L16 -68 Z", "#1a0a0a");
      add("M-26 -86 L26 -86 L26 -80 L-26 -80 Z", "#d6455a");
      break;
    case "monster": {
      const skin = mix(p.near, "#2a5a2a", 0.4);
      add("M-60 -84 L-78 -132 L-40 -96 Z M60 -84 L78 -132 L40 -96 Z", "#e8dcc0");
      add("M-72 0 C-76 -52 -50 -100 0 -104 C50 -100 76 -52 72 0 Z", mix(skin, "#000000", 0.25));
      add(
        "M-30 -104 L-22 -122 L-14 -104 Z M-6 -106 L4 -128 L12 -106 Z M20 -104 L28 -120 L34 -102 Z",
        mix(skin, "#000000", 0.45),
      );
      add("M-44 -30 C-20 -18 20 -18 44 -30 L40 -10 C20 -2 -20 -2 -40 -10 Z", "#1a0606");
      add(
        "M-34 -26 L-30 -16 L-26 -24 Z M-14 -22 L-10 -10 L-6 -21 Z M6 -21 L10 -10 L14 -22 Z M26 -24 L30 -16 L34 -26 Z",
        "#fff",
      );
      add("M-40 -66 L-14 -56 L-16 -48 L-38 -56 Z M40 -66 L14 -56 L16 -48 L38 -56 Z", acc);
      extra += glowAt(-26, -56, 18) + glowAt(26, -56, 18);
      break;
    }
    case "racer": {
      const helmet = acc === "#ffffff" || acc === "#fff8c0" ? "#e83f6f" : mix(acc, "#e83f6f", 0.55);
      add(shoulders, body);
      add("M-62 -8 L62 -8 L62 -16 L-62 -16 Z", helmet);
      add("M-32 -42 C-36 -82 -20 -102 4 -102 C30 -102 38 -82 36 -58 L36 -42 Z", helmet);
      add("M-30 -86 C-10 -98 20 -98 34 -84 L34 -80 C20 -92 -10 -92 -30 -80 Z", "#ffffff");
      add("M-26 -74 L34 -74 L34 -52 L-20 -52 Z", "#0a0a14");
      add("M-18 -70 L30 -70 L29 -67 L-16 -67 Z", mix(acc, "#ffffff", 0.5));
      add("M-32 -48 L36 -48 L36 -42 L-32 -42 Z", mix(helmet, "#000000", 0.35));
      break;
    }
  }
  const k = s / 100;
  const id = uid(c, "rim");
  c.defs.push(`<clipPath id="${id}"><rect x="8" y="-200" width="200" height="200"/></clipPath>`);
  // Each shape then its rim, so the shapes in front hide the rims behind them.
  const shapes = parts
    .map(
      ([d, f]) =>
        `<path d="${d}" fill="${f}"/><path d="${d}" fill="none" stroke="${acc}" stroke-width="2.4" stroke-opacity=".55" clip-path="url(#${id})"/>`,
    )
    .join("");
  return (
    glow(c, x, base - s * 0.6, s * 0.9, acc, 0.22) +
    `<g transform="translate(${x} ${base}) scale(${k})">${shapes}</g>` +
    `<g transform="translate(${x} ${base}) scale(${k})">${extra}</g>`
  );
}

// ---- scenes --------------------------------------------------------------------------------

/** The poster scene of a game, as an SVG of `w`×`h`. */
export function sceneSvg(title: string, look: Look, w: number, h: number): string {
  const wide = w > h;
  const c: Ctx = {
    w,
    h,
    r: rng(seedOf(title)),
    p: paletteOf(look, title),
    defs: [],
    id: 0,
    hz: h * (wide ? 0.62 : 0.6),
    u: Math.min(w, h),
    fx: wide ? 0.66 : 0.5,
    wide,
    hero: (seedOf(title) >>> 5) % 9 < 4,
  };
  const { p, u } = c;
  const X = c.fx * w;
  const hp = look.prop;
  const shot = shotOf(look, title);
  if (look.star) c.hero = false;
  let s = "";
  switch (look.theme) {
    case "valley": {
      if (shot === 1) {
        // A path winding to a village on the horizon, framed by a big tree.
        s += sky(c) + sun(c, X - u * 0.15, c.hz - u * 0.1, u * 0.08) + clouds(c, wide ? 6 : 4, h * 0.08, h * 0.35);
        s += ridge(c, c.hz - u * 0.04, u * 0.08, 0, mix(p.far, p.bottom, 0.4));
        s += houses(
          c,
          c.hz,
          6,
          u * 0.05,
          [mix(p.far, "#ffffff", 0.3), mix(p.near, p.far, 0.6)],
          c.fx - 0.12,
          c.fx + 0.1,
        );
        s += ridge(c, c.hz + u * 0.04, u * 0.04, 0, mix(p.near, p.far, 0.45));
        s += `<rect x="0" y="${c.hz + u * 0.04}" width="${w}" height="${h}" fill="${p.near}"/>`;
        s += `<path d="M${X - u * 0.01} ${c.hz + u * 0.03} C${X + u * 0.15} ${c.hz + u * 0.1} ${X - u * 0.25} ${c.hz + u * 0.2} ${X - u * 0.05} ${h} L${X + u * 0.3} ${h} C${X - u * 0.05} ${c.hz + u * 0.22} ${X + u * 0.25} ${c.hz + u * 0.1} ${X + u * 0.01} ${c.hz + u * 0.03} Z" fill="${mix(p.accent, p.near, 0.4)}"/>`;
        s += roundTrees(
          c,
          c.hz + u * 0.12,
          wide ? 8 : 4,
          u * 0.08,
          mix(p.deep, p.near, 0.3),
          mix(p.near, p.deep, 0.3),
          0.55,
          1,
        );
        const tx = wide ? w * 0.12 : w * 0.08;
        s += `<path d="M${tx - u * 0.04} ${h} Q${tx} ${h * 0.6} ${tx + u * 0.03} ${h * 0.35} L${tx + u * 0.07} ${h * 0.35} Q${tx + u * 0.05} ${h * 0.6} ${tx + u * 0.1} ${h} Z" fill="${p.deep}"/>`;
        for (let i = 0; i < 9; i++)
          s += `<circle cx="${tx + (c.r() - 0.3) * u * 0.45}" cy="${h * (0.12 + c.r() * 0.25)}" r="${u * (0.1 + c.r() * 0.08)}" fill="${mix(p.deep, p.near, c.r() * 0.3)}"/>`;
        if (hp === "lanterns") s += lanterns(c, wide ? 20 : 12, h * 0.15, c.hz);
        s += hero(c, X + u * 0.12, h * 0.95, u * 0.12, mix(p.deep, "#000000", 0.5));
        break;
      }
      s +=
        sky(c) +
        sun(c, X + (wide ? u * 0.25 : u * 0.18), h * 0.24, u * 0.07) +
        clouds(c, wide ? 6 : 4, h * 0.1, h * 0.38);
      s += birds(c, 5, mix(p.deep, p.top, 0.3));
      s += ridge(c, c.hz - u * 0.08, u * 0.12, 0.6, mix(p.far, p.bottom, 0.35), true);
      s += ridge(c, c.hz, u * 0.06, 0, mix(p.near, p.far, 0.55));
      s += roundTrees(c, c.hz + u * 0.02, wide ? 12 : 7, u * 0.09, mix(p.deep, p.far, 0.4), mix(p.near, p.far, 0.4));
      s += ridge(c, c.hz + u * 0.12, u * 0.05, 0, p.near);
      if (hp === "lanterns") s += lanterns(c, wide ? 26 : 16, h * 0.15, c.hz + u * 0.05);
      s += ridge(c, h * 0.9, u * 0.04, 0, p.deep);
      s += roundTrees(
        c,
        h * 0.92,
        3,
        u * 0.22,
        mix(p.deep, "#000000", 0.4),
        mix(p.deep, p.near, 0.3),
        wide ? 0 : 0,
        wide ? 0.25 : 0.2,
      );
      s += hero(c, X + u * 0.1, h * 0.88, u * 0.11, mix(p.deep, "#000000", 0.55));
      break;
    }
    case "sea": {
      if (shot === 1) {
        // A beach: palms, an island on the horizon.
        s += sky(c) + sun(c, X + u * 0.2, h * 0.22, u * 0.08) + clouds(c, 4, h * 0.08, h * 0.3, "#ffffff", 0.7);
        s += water(c, c.hz);
        s += `<path d="M${X - u * 0.3} ${c.hz + 1} Q${X - u * 0.15} ${c.hz - u * 0.12} ${X} ${c.hz + 1} Z" fill="${mix(p.far, p.deep, 0.3)}"/>`;
        s += palm(c, X - u * 0.12, c.hz, u * 0.12, mix(p.far, p.deep, 0.4));
        s += `<path d="M0 ${h * 0.82} Q${w * 0.5} ${h * 0.74} ${w} ${h * 0.8} L${w} ${h} L0 ${h} Z" fill="#f2d9a0"/>`;
        s += `<path d="M0 ${h * 0.82} Q${w * 0.5} ${h * 0.74} ${w} ${h * 0.8}" stroke="#ffffff" stroke-opacity=".7" stroke-width="${u * 0.01}" fill="none"/>`;
        s += palm(c, wide ? w * 0.1 : w * 0.12, h * 1.02, u * 0.6, mix(p.deep, "#000000", 0.2), 1);
        s += palm(c, wide ? w * 0.92 : w * 0.95, h * 1.02, u * 0.45, mix(p.deep, "#000000", 0.35), -1);
        if (hp === "ship" || hp === "lighthouse")
          s += ship(c, X + u * 0.15, c.hz + u * 0.08, u * 0.12, p.deep, "#f4efe6");
        s += hero(c, X + u * 0.05, h * 0.86, u * 0.12, mix(p.deep, "#000000", 0.3));
        break;
      }
      if (shot === 2) {
        // A storm: a wave curling over a small ship.
        s += sky(c) + clouds(c, wide ? 10 : 7, 0, h * 0.3, mix(p.far, "#000000", 0.35), 0.85);
        s += lightning(c, X + u * 0.25, 0, u * 0.45);
        s += water(c, c.hz);
        s += ship(c, X + u * 0.12, c.hz + u * 0.12, u * 0.18, p.deep, mix(p.accent, "#ffffff", 0.3));
        s += wave(c, X - u * 0.3, h * 1.02, u * 0.75, mix(p.far, "#ffffff", 0.15));
        s += rain(c);
        break;
      }
      const night = p.accent === "#e8f0ff";
      s += sky(c);
      if (night || p.top === "#13254f") s += stars(c, 160, c.hz * 0.8);
      s += night ? moon(c, X + u * 0.12, h * 0.2, u * 0.07) : sun(c, X - u * 0.05, c.hz - u * 0.02, u * 0.1);
      if (!night) s += clouds(c, 3, h * 0.12, h * 0.35, mix(p.accent, "#ffffff", 0.4), 0.5);
      s += ridge(c, c.hz + 1, u * 0.05, 0.55, p.far, true);
      if (!hp || hp === "lanterns") s += skyline(c, c.hz + 1, u * 0.12, mix(p.deep, p.far, 0.3), p.accent, 0.8);
      s += water(c, c.hz);
      s += glow(c, X - u * 0.05, c.hz + u * 0.1, u * 0.25, p.accent, 0.25);
      if (hp === "lighthouse") {
        s += `<path d="M${X - u * 0.5} ${h} L${X - u * 0.3} ${h * 0.78} L${X + u * 0.1} ${h * 0.74} L${X + u * 0.5} ${h * 0.8} L${X + u * 0.7} ${h} Z" fill="${p.deep}"/>`;
        s += lighthouse(c, X + u * 0.05, h * 0.75, u * 0.38);
        s += ship(c, X - u * 0.35, c.hz + u * 0.06, u * 0.08, p.deep, mix(p.accent, p.bottom, 0.4));
      } else if (hp === "ship") {
        s += ship(c, X, c.hz + u * 0.18, u * 0.4, p.deep, "#f4efe6");
        s += `<path d="M0 ${h * 0.86} Q${w * 0.25} ${h * 0.8} ${w * 0.5} ${h * 0.86} T${w} ${h * 0.86} L${w} ${h} L0 ${h} Z" fill="${p.deep}" opacity=".85"/>`;
      } else {
        s += ship(c, X + u * 0.1, c.hz + u * 0.25, u * 0.22, p.deep, mix(p.accent, "#ffffff", 0.3));
      }
      break;
    }
    case "neon": {
      if (shot === 1) {
        // A rainy street between towers, signs reflected on the wet road.
        s += sky(c) + stars(c, 60, h * 0.3);
        const vx = X;
        s += skyline(c, c.hz, u * 0.35, mix(p.far, p.deep, 0.3), mix(p.bottom, "#ffffff", 0.3), 1.2);
        s += `<rect x="0" y="${c.hz}" width="${w}" height="${h - c.hz}" fill="${p.deep}"/>`;
        s += `<path d="M${vx - u * 0.02} ${c.hz} L${vx + u * 0.02} ${c.hz} L${vx + w * 0.6} ${h} L${vx - w * 0.6} ${h} Z" fill="${mix(p.near, p.deep, 0.3)}"/>`;
        const cols = [p.bottom, p.accent, "#6ae0ff", "#ff4fd8"];
        for (const side of [-1, 1]) {
          s += `<path d="M${vx + side * u * 0.08} ${c.hz} L${vx + side * w} ${c.hz - h * 0.9} L${vx + side * w} ${h} L${vx + side * u * 0.08} ${c.hz + u * 0.02} Z" fill="${p.near}"/>`;
          for (let i = 0; i < 6; i++) {
            const t = 0.15 + i * 0.15;
            const sx = vx + side * (u * 0.08 + t * (w - u * 0.08)) * 0.9;
            const sy = c.hz - t * h * 0.5 - u * 0.05;
            const sw = u * 0.04 * (0.5 + t * 2);
            const col = cols[(i + (side > 0 ? 1 : 0)) % 4];
            s +=
              glow(c, sx, sy, sw * 1.6, col, 0.5) +
              `<rect x="${sx - sw * 0.15}" y="${sy - sw}" width="${sw * 0.3}" height="${sw * 2}" rx="${sw * 0.06}" fill="${col}"/>`;
            s += `<rect x="${sx - sw * 0.15}" y="${c.hz + (c.hz - sy) * 0.3}" width="${sw * 0.3}" height="${sw * 2.4}" fill="${col}" opacity=".25"/>`;
          }
        }
        if (hp === "car") s += car(c, X, h * 0.9, u * 0.3, "#e83f6f");
        if (hp === "owl") s += owl(c, X + u * 0.05, h * 0.3, u * 0.18);
        s += rain(c);
        s += hero(c, X - u * 0.12, h * 0.95, u * 0.16, "#000000");
        break;
      }
      const sx = X + (c.r() - 0.5) * u * 0.35;
      s +=
        sky(c) +
        stars(c, 120, c.hz * 0.7) +
        synthSun(c, sx, c.hz - u * (0.02 + c.r() * 0.12), u * (0.14 + c.r() * 0.14));
      s += ridge(c, c.hz, u * (0.05 + c.r() * 0.12), 0.55, p.far, true);
      if (c.r() < 0.7)
        s += skyline(c, c.hz + 1, u * (0.14 + c.r() * 0.2), p.near, mix(p.bottom, "#ffffff", 0.3), 0.5 + c.r());
      s += grid(c, c.hz, p.bottom);
      if (hp === "car") s += car(c, X, h * 0.88, u * 0.3, "#e83f6f");
      if (hp === "owl") s += owl(c, X + u * 0.05, h * 0.75, u * 0.2);
      if (hp === "storm") s += lightning(c, X - u * 0.25, 0, u * 0.6) + lightning(c, X + u * 0.3, h * 0.05, u * 0.45);
      break;
    }
    case "space": {
      if (shot === 1) {
        // On a rocky moon, a huge ringed planet rising.
        s += sky(c) + stars(c, 300, h);
        const hue = ["#c86a4a", "#4a8ac8", "#8a5ac8", "#4ab08a", "#d0a040"][Math.floor(c.r() * 5)];
        s += planet(c, X + u * 0.12, c.hz - u * 0.22, u * 0.22, mix(hue, p.accent, 0.15), true);
        s += ridge(c, c.hz + u * 0.05, u * 0.1, 0.55, mix(p.far, p.deep, 0.5), true);
        s += `<rect x="0" y="${c.hz + u * 0.1}" width="${w}" height="${h}" fill="${mix(p.far, p.deep, 0.6)}"/>`;
        s += craters(c, c.hz + u * 0.12, wide ? 18 : 10, mix(p.far, p.deep, 0.6));
        if (hp === "comet") s += comet(c, X - u * 0.25, h * 0.2, u * 0.1, -20);
        if (hp === "rocket") s += rocket(c, X - u * 0.25, h * 0.75, u * 0.2, 0);
        if (hp === "planes") s += paperPlane(c, X - u * 0.2, h * 0.3, u * 0.14, -12);
        if (hp === "bubbles") s += planet(c, X - u * 0.3, h * 0.2, u * 0.06, "#6ad1a8", false);
        s += hero(c, X + u * 0.2, h * 0.9, u * 0.14, "#000000");
        break;
      }
      s += sky(c) + stars(c, 380, h);
      s += glow(c, w * 0.25, h * 0.35, u * 0.6, p.far, 0.45) + glow(c, w * 0.8, h * 0.6, u * 0.5, p.accent, 0.12);
      const side = c.r() < 0.5 ? -1 : 1;
      const big = c.r() < 0.35;
      const hue = ["#c86a4a", "#4a8ac8", "#8a5ac8", "#4ab08a", "#d0a040"][Math.floor(c.r() * 5)];
      if (big) s += planet(c, X + side * u * 0.1, h * 1.05, u * 0.75, mix(hue, p.far, 0.3), false);
      else
        s += planet(
          c,
          X + side * u * 0.17,
          h * (0.25 + c.r() * 0.15),
          u * (0.14 + c.r() * 0.1),
          mix(hue, p.accent, 0.25),
          c.r() < 0.6,
        );
      s += planet(
        c,
        X - side * u * 0.3,
        h * (0.12 + c.r() * 0.15),
        u * (0.03 + c.r() * 0.04),
        mix(p.accent, "#ffffff", 0.2),
        false,
      );
      if (hp === "comet") s += comet(c, X - u * 0.1, h * 0.6, u * 0.12, -28);
      if (hp === "rocket") s += rocket(c, X - u * 0.12, h * 0.62, u * 0.18, 30);
      if (hp === "planes") s += paperPlane(c, X - u * 0.2, h * 0.65, u * 0.14, -12);
      if (hp === "bubbles") s += planet(c, X - u * 0.2, h * 0.7, u * 0.07, "#6ad1a8", false);
      if (!big) {
        s += `<path d="M0 ${h} L0 ${h * 0.86} Q${w * 0.3} ${h * 0.8} ${w * 0.55} ${h * 0.88} T${w} ${h * 0.84} L${w} ${h} Z" fill="${p.near}"/>`;
        s += hero(c, X + u * 0.18, h * 0.86, u * 0.1, mix(p.deep, "#000000", 0.3));
      }
      break;
    }
    case "desert": {
      if (shot === 1) {
        // A canyon of mesas and cacti, the western.
        s += sky(c) + sun(c, X - u * 0.2, h * 0.2, u * 0.07) + birds(c, 3, p.deep);
        s += mesa(c, X - u * 0.35, c.hz, u * 0.4, u * 0.22, mix(p.far, p.top, 0.2));
        s += mesa(c, X + u * 0.3, c.hz, u * 0.3, u * 0.32, mix(p.far, p.top, 0.1));
        s += ridge(c, c.hz, u * 0.02, 0, p.far);
        s += mesa(c, X + u * 0.05, c.hz + u * 0.1, u * 0.25, u * 0.14, mix(p.near, p.far, 0.4));
        s += `<rect x="0" y="${c.hz + u * 0.1}" width="${w}" height="${h}" fill="${mix(p.near, p.far, 0.3)}"/>`;
        s += ridge(c, c.hz + u * 0.25, u * 0.04, 0, p.near);
        s += cactus(c, X - u * 0.3, h * 0.92, u * 0.35, mix(p.deep, "#2a4a1a", 0.4));
        s += cactus(c, X + u * 0.32, c.hz + u * 0.2, u * 0.12, mix(p.deep, "#2a4a1a", 0.3));
        s += ridge(c, h * 0.95, u * 0.02, 0, p.deep);
        s += hero(c, X + u * 0.05, h * 0.94, u * 0.13, mix(p.deep, "#000000", 0.4));
        break;
      }
      s += sky(c) + sun(c, X + u * 0.05, c.hz - u * 0.12, u * 0.12) + birds(c, 3, p.deep);
      if (hp === "domes") s += domes(c, c.hz + u * 0.02, u * 0.22, mix(p.far, p.top, 0.25));
      s += ridge(c, c.hz, u * 0.04, 0, p.far);
      s += ridge(c, c.hz + u * 0.1, u * 0.06, 0, mix(p.near, p.far, 0.4));
      s += ridge(c, c.hz + u * 0.22, u * 0.07, 0, p.near);
      s += `<g opacity=".5">${clouds(c, 4, h * 0.85, h * 0.95, mix(p.bottom, p.near, 0.4), 0.6)}</g>`;
      s += ridge(c, h * 0.95, u * 0.03, 0, p.deep);
      s += hero(c, X - u * 0.1, h * 0.93, u * 0.13, mix(p.deep, "#000000", 0.4));
      break;
    }
    case "castle": {
      if (shot === 1) {
        // The castle up close on its cliff, seen from below, torches lit.
        s += sky(c) + stars(c, 120, c.hz) + moon(c, X + u * 0.28, h * 0.14, u * 0.08);
        if (hp === "dragon") s += dragon(c, X - u * 0.2, h * 0.22, u * 0.3, mix(p.deep, p.top, 0.15));
        else s += birds(c, 6, mix(p.deep, p.top, 0.2));
        s += `<path d="M${X - u * 0.55} ${h} L${X - u * 0.35} ${h * 0.58} L${X - u * 0.1} ${h * 0.52} L${X + u * 0.2} ${h * 0.55} L${X + u * 0.45} ${h * 0.7} L${X + u * 0.6} ${h} Z" fill="${mix(p.near, p.deep, 0.4)}"/>`;
        s += castle(c, X - u * 0.05, h * 0.56, u * 0.44, mix(p.near, p.far, 0.15), p.accent);
        if (hp === "bell") s += bell(c, X + u * 0.15, h * 0.12, u * 0.08);
        s += lanterns(c, 6, h * 0.45, h * 0.7);
        s += pines(c, h * 0.92, wide ? 20 : 10, u * 0.18, p.deep);
        s += hero(c, X + u * 0.3, h * 0.98, u * 0.14, "#000000", true);
        break;
      }
      s += sky(c) + stars(c, 90, c.hz * 0.6) + moon(c, X - u * 0.2, h * 0.17, u * 0.06);
      if (hp === "dragon") s += dragon(c, X + u * 0.16, h * 0.28, u * 0.35, mix(p.deep, p.top, 0.15));
      else s += birds(c, 6, mix(p.deep, p.top, 0.2));
      s += snowRidge(c, c.hz - u * 0.04, u * 0.4, mix(p.far, p.bottom, 0.25));
      s += ridge(c, c.hz + u * 0.06, u * 0.08, 0.6, p.far, true);
      if (hp === "bell") s += bell(c, X, h * 0.3, u * 0.12);
      s += castle(c, X + u * 0.06, c.hz + u * 0.04, u * 0.3, mix(p.near, p.far, 0.2), p.accent);
      s += pines(c, c.hz + u * 0.14, wide ? 30 : 16, u * 0.1, p.near);
      s += ridge(c, h * 0.86, u * 0.05, 0.55, p.deep, true);
      s += hero(c, X - u * 0.3, h * 0.85, u * 0.12, mix(p.deep, "#000000", 0.5), true);
      break;
    }
    case "ember": {
      if (shot === 1) {
        // A river of lava through black rock, a stone bridge over it.
        s += sky(c) + embers(c, 160);
        s += ridge(c, c.hz - u * 0.1, u * 0.12, 0.6, p.far, true);
        s += ridge(c, c.hz, u * 0.06, 0.6, p.near, true);
        const lv = uid(c, "lr");
        c.defs.push(
          `<linearGradient id="${lv}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe07a"/><stop offset="1" stop-color="#ff4a1a"/></linearGradient>`,
        );
        s += `<path d="M${X - u * 0.02} ${c.hz} C${X + u * 0.2} ${c.hz + u * 0.1} ${X - u * 0.35} ${c.hz + u * 0.2} ${X - u * 0.2} ${h} L${X + u * 0.35} ${h} C${X} ${c.hz + u * 0.25} ${X + u * 0.3} ${c.hz + u * 0.1} ${X + u * 0.02} ${c.hz} Z" fill="url(#${lv})"/>`;
        s += glow(c, X, c.hz + u * 0.25, u * 0.5, "#ff6a2a", 0.4);
        const by = c.hz + u * 0.18;
        s += `<path d="M0 ${by} L${w} ${by} L${w} ${by + u * 0.04} L0 ${by + u * 0.04} Z" fill="${p.deep}"/>`;
        for (let i = -6; i <= 6; i++)
          s += `<rect x="${X + i * u * 0.08}" y="${by - u * 0.03}" width="${u * 0.02}" height="${u * 0.03}" fill="${p.deep}"/>`;
        s += `<path d="M0 ${h} L0 ${h * 0.75} L${w * 0.2} ${h * 0.8} L${w * 0.25} ${h} Z M${w} ${h} L${w} ${h * 0.7} L${w * 0.8} ${h * 0.82} L${w * 0.75} ${h} Z" fill="${p.deep}"/>`;
        s += hero(c, X + u * 0.05, by, u * 0.1, "#000000");
        break;
      }
      s += sky(c) + embers(c, 120);
      s += ridge(c, c.hz - u * 0.05, u * 0.08, 0.6, p.far, true);
      s += volcano(c, X + (c.r() - 0.5) * u * 0.4, c.hz + u * 0.02, u * (0.26 + c.r() * 0.16));
      s += ridge(c, c.hz + u * 0.08, u * 0.05, 0.55, p.near, true);
      if (hp === "ship") s += water(c, c.hz + u * 0.16);
      s += `<path d="M${X - u * 0.6} ${h} L${X - u * 0.4} ${h * 0.84} L${X - u * 0.15} ${h * 0.82} L${X} ${h} Z" fill="${p.deep}"/>`;
      s += `<path d="M0 ${h} L0 ${h * 0.9} L${w} ${h * 0.92} L${w} ${h} Z" fill="${p.deep}"/>`;
      s += hero(c, X - u * 0.3, h * 0.835, u * 0.12, "#000000");
      break;
    }
    case "peaks": {
      if (shot === 1) {
        // A frozen lake mirroring the peaks, a lone cabin with a lit window.
        s += sky(c);
        if (hp === "aurora") s += stars(c, 200, c.hz) + aurora(c);
        else s += sun(c, X - u * 0.2, h * 0.2, u * 0.06) + clouds(c, 3, h * 0.1, h * 0.3, "#ffffff", 0.6);
        const peaksSvg = snowRidge(c, c.hz, u * 0.5, mix(p.near, p.deep, 0.35));
        s += peaksSvg;
        s += `<g transform="translate(0 ${2 * c.hz}) scale(1 -1)" opacity=".35">${peaksSvg}</g>`;
        s += `<rect x="0" y="${c.hz}" width="${w}" height="${h - c.hz}" fill="${mix(p.bottom, "#ffffff", 0.3)}" opacity=".55"/>`;
        for (let i = 0; i < 8; i++)
          s += `<rect x="${c.r() * w}" y="${c.hz + c.r() * (h - c.hz) * 0.5}" width="${u * (0.05 + c.r() * 0.15)}" height="${u * 0.003}" fill="#fff" opacity=".6"/>`;
        s += `<path d="M0 ${h * 0.84} Q${w * 0.3} ${h * 0.8} ${w * 0.6} ${h * 0.86} T${w} ${h * 0.84} L${w} ${h} L0 ${h} Z" fill="#f2f6ff"/>`;
        const cx = X + u * 0.22;
        s += `<rect x="${cx - u * 0.07}" y="${h * 0.84 - u * 0.09}" width="${u * 0.14}" height="${u * 0.09}" fill="#6a3a2a"/><path d="M${cx - u * 0.09} ${h * 0.84 - u * 0.09} L${cx} ${h * 0.84 - u * 0.16} L${cx + u * 0.09} ${h * 0.84 - u * 0.09} Z" fill="#f2f6ff"/><rect x="${cx - u * 0.02}" y="${h * 0.84 - u * 0.065}" width="${u * 0.035}" height="${u * 0.03}" fill="${p.accent === "#ffffff" ? "#ffd27a" : p.accent}"/>`;
        s += smoke(c, cx + u * 0.04, h * 0.84 - u * 0.17, u * 0.06, "#ffffff", 1);
        s += pines(c, h * 0.86, wide ? 10 : 5, u * 0.14, p.deep, 0, 0.3);
        s += hero(c, X - u * 0.1, h * 0.9, u * 0.12, p.deep);
        break;
      }
      s += sky(c);
      if (hp === "aurora") s += stars(c, 200, c.hz) + aurora(c);
      else if (hp === "storm") s += clouds(c, wide ? 9 : 6, 0, h * 0.25, mix(p.far, "#000000", 0.4), 0.8);
      else s += sun(c, X + u * 0.2, h * 0.2, u * 0.06) + clouds(c, 4, h * 0.15, h * 0.4, "#ffffff", 0.6);
      s += snowRidge(c, c.hz - u * 0.12, u * 0.55, mix(p.far, p.bottom, 0.2));
      s += snowRidge(c, c.hz + u * 0.04, u * 0.3, p.near);
      s += pines(c, c.hz + u * 0.15, wide ? 30 : 18, u * 0.1, p.deep);
      s += `<path d="M0 ${h * 0.84} Q${w * 0.5} ${h * 0.78} ${w} ${h * 0.86} L${w} ${h} L0 ${h} Z" fill="#f2f6ff"/>`;
      s += hero(c, X + u * 0.05, h * 0.82, u * 0.12, p.deep);
      if (hp === "storm") s += lightning(c, X - u * 0.15, 0, u * 0.5) + rain(c);
      break;
    }
    case "road": {
      if (shot === 1) {
        // A mountain road seen from above, curving away between pines.
        s += sky(c) + sun(c, X + u * 0.2, h * 0.16, u * 0.07) + clouds(c, 4, h * 0.05, h * 0.25, "#ffffff", 0.6);
        s += snowRidge(c, h * 0.4, u * 0.3, p.far);
        s += `<rect x="0" y="${h * 0.4}" width="${w}" height="${h}" fill="${p.near}"/>`;
        const rd = `M${X - u * 0.6} ${h} C${X - u * 0.4} ${h * 0.75} ${X + u * 0.45} ${h * 0.7} ${X + u * 0.25} ${h * 0.55} S${X - u * 0.2} ${h * 0.45} ${X - u * 0.05} ${h * 0.4}`;
        s += `<path d="${rd}" fill="none" stroke="#e8e0d0" stroke-width="${u * 0.2}" stroke-linecap="round"/>`;
        s += `<path d="${rd}" fill="none" stroke="#2a2630" stroke-width="${u * 0.17}" stroke-linecap="round"/>`;
        s += `<path d="${rd}" fill="none" stroke="${p.accent}" stroke-width="${u * 0.008}" stroke-dasharray="${u * 0.04} ${u * 0.035}"/>`;
        s += pines(c, h * 0.62, wide ? 14 : 7, u * 0.1, p.deep, 0, 0.3);
        s += pines(c, h * 0.5, wide ? 10 : 5, u * 0.07, mix(p.deep, p.near, 0.3), 0.6, 1);
        s += pines(c, h * 1.02, 3, u * 0.22, mix(p.deep, "#000000", 0.3), 0.75, 1);
        s += car(c, X + u * 0.1, h * 0.8, u * 0.22, "#f2b134");
        s += car(c, X + u * 0.12, h * 0.56, u * 0.08, "#3a86ff");
        break;
      }
      s += sky(c) + sun(c, X, c.hz - u * 0.05, u * 0.1) + clouds(c, 3, h * 0.1, h * 0.3, "#ffffff", 0.5);
      s += snowRidge(c, c.hz, u * 0.3, p.far);
      s += ridge(c, c.hz + 2, u * 0.02, 0, p.near);
      s += `<rect x="0" y="${c.hz + u * 0.01}" width="${w}" height="${h - c.hz}" fill="${p.near}"/>`;
      s += road(c, c.hz + u * 0.01);
      s += car(c, X + u * 0.04, h * 0.9, u * 0.3, "#f2b134");
      s += car(c, X - u * 0.1, c.hz + u * 0.12, u * 0.07, "#3a86ff");
      break;
    }
    case "town": {
      if (shot === 1) {
        // Rooftops at night, a big moon, chimneys and lit windows.
        s += sky(c) + stars(c, 140, h * 0.5) + moon(c, X - u * 0.12, h * 0.4, u * 0.14);
        if (hp === "balloons") s += balloons(c, 7);
        if (hp === "bubbles") s += bubbles(c, 18);
        s += rooftops(c, c.hz, mix(p.far, p.top, 0.5), mix(p.accent, "#ffd27a", 0.4));
        if (hp === "clock") s += clockTower(c, X + u * 0.2, c.hz + u * 0.05, u * 0.5, mix(p.deep, p.far, 0.5));
        s += rooftops(c, c.hz + u * 0.2, mix(p.deep, p.top, 0.2), "#ffd27a");
        s += `<rect x="0" y="${h * 0.9}" width="${w}" height="${h}" fill="${mix(p.deep, "#000000", 0.4)}"/>`;
        s += hero(c, X + u * 0.12, c.hz + u * 0.03, u * 0.1, mix(p.deep, "#000000", 0.5));
        break;
      }
      s += sky(c) + sun(c, X + u * 0.25, h * 0.18, u * 0.06) + clouds(c, 5, h * 0.08, h * 0.35);
      if (hp === "balloons") s += balloons(c, 9);
      if (hp === "bubbles") s += bubbles(c, 22);
      s += ridge(c, c.hz - u * 0.05, u * 0.06, 0, p.far);
      s += houses(c, c.hz + u * 0.04, wide ? 14 : 8, u * 0.11, [mix(p.far, p.top, 0.3), mix(p.near, p.far, 0.5)]);
      if (hp === "clock") s += clockTower(c, X, c.hz + u * 0.1, u * 0.42, mix(p.near, "#ffffff", 0.2));
      s += houses(c, c.hz + u * 0.2, wide ? 9 : 5, u * 0.18, ["#f2e8cf", "#f4a261", "#e9c46a", p.near]);
      s += `<rect x="0" y="${c.hz + u * 0.2}" width="${w}" height="${h}" fill="${mix(p.deep, p.near, 0.4)}"/>`;
      s += `<rect x="0" y="${c.hz + u * 0.2}" width="${w}" height="${u * 0.015}" fill="#000" opacity=".2"/>`;
      s += hero(c, X - u * 0.1, h * 0.92, u * 0.12, mix(p.deep, "#000000", 0.5));
      break;
    }
    case "sky": {
      if (shot === 1) {
        // An airship sailing above a sea of clouds.
        s += sky(c) + sun(c, X - u * 0.25, h * 0.6, u * 0.1);
        s += clouds(c, wide ? 8 : 5, h * 0.1, h * 0.4, p.far, 0.6);
        s += airship(c, X + u * 0.05, h * 0.42, u * 0.3, mix(p.near, "#ffffff", 0.15));
        if (hp === "kites") s += kites(c, 4);
        if (hp === "planes") s += paperPlane(c, X - u * 0.3, h * 0.2, u * 0.1, -10);
        s += clouds(c, wide ? 16 : 10, h * 0.7, h * 1.0, "#ffffff", 0.95);
        s += birds(c, 5, mix(p.deep, p.top, 0.3));
        break;
      }
      s += sky(c) + sun(c, X + u * 0.25, h * 0.15, u * 0.06) + clouds(c, wide ? 12 : 8, h * 0.05, h * 0.9, p.far, 0.9);
      s += island(c, X - u * 0.25, h * 0.42, u * 0.25);
      s += island(c, X + u * 0.15, h * 0.6, u * 0.4);
      if (hp === "kites") s += kites(c, 5);
      if (hp === "planes") s += paperPlane(c, X - u * 0.05, h * 0.3, u * 0.12, -10);
      s += hero(c, X + u * 0.15, h * 0.585, u * 0.08, mix(p.deep, "#000000", 0.5));
      s += clouds(c, 3, h * 0.88, h * 1.02, "#ffffff", 0.95);
      break;
    }
    case "jungle": {
      s += sky(c) + sun(c, X + u * 0.15, h * 0.22, u * 0.08);
      s += ridge(c, c.hz - u * 0.1, u * 0.1, 0, mix(p.far, p.bottom, 0.5));
      s += fog(c, c.hz - u * 0.05, 6, "#ffffff");
      s += ziggurat(c, X, c.hz + u * 0.02, u * 0.5, mix(p.far, "#8a8a6a", 0.4), p.accent);
      s += roundTrees(c, c.hz + u * 0.1, wide ? 16 : 9, u * 0.12, mix(p.deep, p.near, 0.4), mix(p.near, p.far, 0.3));
      s += fog(c, c.hz + u * 0.1, 5, "#ffffff");
      s += `<rect x="0" y="${c.hz + u * 0.1}" width="${w}" height="${h}" fill="${mix(p.near, p.deep, 0.4)}"/>`;
      s += vines(c, wide ? 10 : 6, mix(p.deep, p.near, 0.3));
      s += leafFrame(c, p.near, wide ? 16 : 12);
      s += leafFrame(c, p.deep, wide ? 10 : 8);
      s += hero(c, X - u * 0.05, h * 0.92, u * 0.14, "#000000");
      break;
    }
    case "underwater": {
      s += sky(c) + rays(c, wide ? 12 : 8, p.accent, 0.22);
      s += school(c, 18, X - u * 0.2, h * 0.3, u * 0.25, mix(p.accent, p.far, 0.3));
      s += ridge(c, h * 0.75, u * 0.06, 0.55, mix(p.far, p.deep, 0.4), true);
      for (let i = 0; i < 3; i++) {
        const cx = X + (i - 1) * u * 0.14 - u * 0.15;
        s += `<rect x="${cx}" y="${h * 0.62 + i * u * 0.03}" width="${u * 0.05}" height="${u * 0.25}" fill="${mix(p.far, p.deep, 0.3)}"/><rect x="${cx - u * 0.01}" y="${h * 0.62 + i * u * 0.03}" width="${u * 0.07}" height="${u * 0.02}" fill="${mix(p.far, p.deep, 0.2)}"/>`;
      }
      s += ridge(c, h * 0.88, u * 0.04, 0, p.deep);
      s += seaweed(c, wide ? 18 : 10, h, u * 0.35, mix(p.near, "#2a8a4a", 0.5));
      s += coral(c, X + u * 0.3, h * 0.95, u * 0.3, "#ff7a8a");
      s += coral(c, X - u * 0.38, h * 0.97, u * 0.22, "#ffb347");
      if (hp === "submarine") s += submarine(c, X + u * 0.12, h * 0.48, u * 0.22);
      else s += fish(c, X + u * 0.15, h * 0.5, u * 0.12, "#ffb347", true);
      s += bubbles(c, 14);
      break;
    }
    case "cave": {
      s += `<rect width="${w}" height="${h}" fill="${p.bottom}"/>` + glow(c, X, h * 0.55, u * 0.7, p.accent, 0.25);
      s += ridge(c, h * 0.62, u * 0.12, 0.6, p.far, true);
      s += crystals(c, X - u * 0.22, h * 0.72, u * 0.2, p.accent);
      s += crystals(c, X + u * 0.25, h * 0.68, u * 0.14, mix(p.accent, "#ff7ad8", 0.4));
      s += `<rect x="0" y="${h * 0.72}" width="${w}" height="${h}" fill="${p.near}"/>`;
      s += rails(c, h * 0.62, "#9a8a7a");
      s += lanterns(c, 4, h * 0.3, h * 0.55);
      s += crystals(c, X + u * 0.05, h * 0.98, u * 0.12, p.accent);
      s += caveMouth(c, p.deep);
      s += hero(c, X - u * 0.15, h * 0.9, u * 0.14, "#000000");
      break;
    }
    case "winter": {
      s += sky(c);
      s +=
        p.top === "#0f1a3a"
          ? stars(c, 160, c.hz) + moon(c, X + u * 0.2, h * 0.18, u * 0.06)
          : sun(c, X + u * 0.2, h * 0.2, u * 0.06);
      s += snowRidge(c, c.hz - u * 0.06, u * 0.3, p.far);
      s += pines(c, c.hz + u * 0.04, wide ? 20 : 12, u * 0.1, mix(p.deep, p.far, 0.3));
      s += `<rect x="0" y="${c.hz + u * 0.04}" width="${w}" height="${h}" fill="${p.near}"/>`;
      const hs = houses(c, c.hz + u * 0.2, wide ? 8 : 5, u * 0.15, ["#8a4a3a", "#6a5a8a", "#4a6a8a"]);
      s += hs.replace(/<path d="(M[^"]+)" fill="#[0-9a-f]{6}"\/>/g, `<path d="$1" fill="#f4f8ff"/>`);
      s += `<path d="M0 ${h * 0.82} Q${w * 0.5} ${h * 0.76} ${w} ${h * 0.82} L${w} ${h} L0 ${h} Z" fill="${p.near}"/>`;
      s += snowman(c, X + u * 0.28, h * 0.88, u * 0.22);
      s += pines(c, h * 0.98, 3, u * 0.25, mix(p.deep, "#000000", 0.3), 0, 0.2);
      s += snowfall(c, wide ? 260 : 160);
      s += hero(c, X - u * 0.05, h * 0.9, u * 0.12, p.deep);
      break;
    }
    case "factory": {
      s += sky(c) + sun(c, X - u * 0.2, c.hz - u * 0.15, u * 0.12);
      s += factory(c, c.hz, mix(p.far, p.deep, 0.3), p.accent);
      s += `<rect x="0" y="${c.hz}" width="${w}" height="${h}" fill="${p.near}"/>`;
      s += pipes(c, c.hz + u * 0.06, mix(p.far, "#c08a4a", 0.4));
      s += gear(c, X + u * 0.28, h * 0.82, u * 0.22, 12, mix(p.deep, "#c08a4a", 0.35), c.r() * 30);
      s += gear(c, X - u * 0.02, h * 0.9, u * 0.12, 9, mix(p.deep, "#d0a040", 0.4), c.r() * 30);
      s += gear(c, X - u * 0.4, h * 0.75, u * 0.16, 10, mix(p.deep, "#c08a4a", 0.25), c.r() * 30);
      s += hero(c, X - u * 0.12, h * 0.98, u * 0.14, "#000000");
      break;
    }
    case "fair": {
      const night = p.top === "#1a1040";
      s += sky(c) + (night ? stars(c, 120, c.hz) : clouds(c, 5, h * 0.05, h * 0.3));
      if (hp === "fireworks" || night) s += fireworks(c, 4);
      if (hp === "balloons") s += balloons(c, 8);
      s += ferrisWheel(c, X + u * 0.18, c.hz + u * 0.1, u * 0.3, mix(p.deep, p.far, 0.4));
      s += `<rect x="0" y="${c.hz + u * 0.1}" width="${w}" height="${h}" fill="${p.near}"/>`;
      s += tent(c, X - u * 0.22, c.hz + u * 0.22, u * 0.38, "#e63946", "#f4efe6");
      s += tent(c, X + u * 0.4, c.hz + u * 0.24, u * 0.22, "#3a86ff", "#ffd166");
      s += stringLights(c, h * 0.5, u * 0.08, p.accent);
      s += stringLights(c, h * 0.72, u * 0.06, p.accent);
      s += hero(c, X + u * 0.05, h * 0.95, u * 0.14, "#000000");
      break;
    }
    case "train": {
      s += sky(c) + sun(c, X - u * 0.25, c.hz - u * 0.1, u * 0.1) + clouds(c, 4, h * 0.05, h * 0.3, "#ffffff", 0.5);
      s += snowRidge(c, c.hz, u * 0.35, p.far);
      s += ridge(c, c.hz + u * 0.1, u * 0.05, 0, mix(p.near, p.far, 0.5));
      s += viaduct(c, h * 0.68, p.near);
      s += locomotive(c, X + u * 0.15, h * 0.68, u * 0.32, "#2a3a5a");
      s += pines(c, h * 1.02, wide ? 12 : 6, u * 0.18, p.deep);
      break;
    }
    case "swamp": {
      s += sky(c) + stars(c, 80, c.hz * 0.6) + moon(c, X + u * 0.15, h * 0.22, u * 0.14);
      s += birds(c, 4, "#000000");
      s += ridge(c, c.hz - u * 0.04, u * 0.05, 0, p.far);
      s += mansion(c, X - u * 0.05, c.hz - u * 0.02, u * 0.32, mix(p.far, p.deep, 0.5), p.accent);
      s += fog(c, c.hz, 8, mix(p.bottom, "#ffffff", 0.4));
      s += water(c, c.hz + u * 0.02);
      s += deadTree(c, wide ? w * 0.15 : w * 0.1, h * 0.95, u * 0.75, p.deep);
      s += deadTree(c, wide ? w * 0.9 : w * 0.92, h * 0.98, u * 0.55, p.deep);
      s += `<path d="M0 ${h * 0.9} Q${w * 0.3} ${h * 0.86} ${w * 0.6} ${h * 0.92} T${w} ${h * 0.9} L${w} ${h} L0 ${h} Z" fill="${p.deep}"/>`;
      s += fireflies(c, 16, h * 0.5, h * 0.9);
      s += fog(c, h * 0.9, 6, mix(p.bottom, "#ffffff", 0.4));
      s += hero(c, X + u * 0.2, h * 0.9, u * 0.12, "#000000");
      break;
    }
    case "moonbase": {
      const earth = p.accent === "#7ad0ff";
      s += sky(c) + stars(c, 300, h * 0.7);
      s += earth
        ? planet(c, X - u * 0.2, h * 0.38, u * 0.12, "#3a7ad0", false) +
          `<circle cx="${X - u * 0.23}" cy="${h * 0.36}" r="${u * 0.05}" fill="#4ab08a" opacity=".7"/>`
        : planet(c, X - u * 0.2, h * 0.18, u * 0.05, "#e0c0a0", false) +
          planet(c, X + u * 0.25, h * 0.1, u * 0.03, "#c0a0a0", false);
      s += ridge(c, c.hz - u * 0.02, u * 0.08, 0.55, p.far, true);
      s += `<rect x="0" y="${c.hz}" width="${w}" height="${h}" fill="${p.near}"/>`;
      s += baseDome(c, X + u * 0.15, c.hz + u * 0.06, u * 0.16, "#e8ecf2");
      s += baseDome(c, X - u * 0.15, c.hz + u * 0.04, u * 0.09, "#d8dce4");
      s += `<rect x="${X - u * 0.08}" y="${c.hz + u * 0.02}" width="${u * 0.12}" height="${u * 0.025}" fill="#c0c4cc"/>`;
      s += dish(c, X + u * 0.38, c.hz + u * 0.06, u * 0.2, "#c0c4cc");
      s += craters(c, c.hz + u * 0.1, wide ? 16 : 9, p.near);
      if (hp === "rover") s += rover(c, X - u * 0.2, h * 0.88, u * 0.22);
      else if (hp === "rocket") s += rocket(c, X - u * 0.3, h * 0.5, u * 0.18, 0);
      s += hero(c, X + u * 0.12, h * 0.93, u * 0.13, mix(p.deep, "#000000", 0.4));
      break;
    }
    case "farm": {
      s += sky(c) + sun(c, X - u * 0.15, c.hz - u * 0.08, u * 0.1) + clouds(c, 5, h * 0.06, h * 0.32);
      s += ridge(c, c.hz - u * 0.03, u * 0.05, 0, p.far);
      s += roundTrees(c, c.hz, wide ? 8 : 4, u * 0.08, mix(p.deep, p.far, 0.4), mix(p.far, p.deep, 0.2));
      s += fields(c, c.hz, p.near, mix(p.near, "#7aa040", 0.35));
      s += barn(c, X + u * 0.2, c.hz + u * 0.12, u * 0.3);
      s += windmill(c, X - u * 0.3, c.hz + u * 0.06, u * 0.32, mix(p.deep, p.far, 0.3));
      s += hay(c, X - u * 0.15, h * 0.9, u * 0.16) + hay(c, X + u * 0.35, h * 0.95, u * 0.2);
      s += birds(c, 4, p.deep);
      s += hero(c, X + u * 0.02, h * 0.92, u * 0.12, mix(p.deep, "#000000", 0.5));
      break;
    }
  }
  if (look.star) {
    const sh = uid(c, "sh");
    c.defs.push(
      `<linearGradient id="${sh}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".55"/></linearGradient>`,
    );
    s += `<rect y="${h * 0.45}" width="${w}" height="${h * 0.55}" fill="url(#${sh})"/>`;
    s += starBust(c, look.star, wide ? w * 0.7 : X, h * 1.01, wide ? h * 0.52 : h * 0.4);
  }
  s += vignette(c);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs>${c.defs.join("")}</defs>${s}</svg>`;
}

// ---- logo ----------------------------------------------------------------------------------

/** The game's own lettering, or one of those that suit its genre and theme, picked from its title. */
export function logoStyle(look: Look, title: string): LogoStyle {
  if (look.logo) return look.logo;
  const pick = (a: LogoStyle[]) => a[(seedOf(title) >>> 3) % a.length];
  if (look.theme === "swamp") return "horror";
  if (look.genre === "Racing") return pick(["rally", "chrome"]);
  if (look.theme === "neon") return look.genre === "Puzzle" ? "cute" : pick(["space", "neon", "chrome"]);
  if (look.theme === "space" || look.theme === "moonbase")
    return look.genre === "Puzzle" ? pick(["cute", "pixel"]) : pick(["space", "chrome", "pixel"]);
  if (look.genre === "Fighting" || look.genre === "Shoot'em up") return pick(["arcade", "chrome", "pixel"]);
  if (look.genre === "Platform" || look.genre === "Puzzle" || look.genre === "Sports")
    return pick(["cute", "pixel", "brush"]);
  return pick(["fantasy", "banner", "brush"]);
}

/** A 5×7 bitmap font for the pixel logos: one number per row, the high bit on the left. */
const PIXEL: Record<string, number[]> = {
  A: [14, 17, 17, 31, 17, 17, 17],
  B: [30, 17, 17, 30, 17, 17, 30],
  C: [14, 17, 16, 16, 16, 17, 14],
  D: [30, 17, 17, 17, 17, 17, 30],
  E: [31, 16, 16, 30, 16, 16, 31],
  F: [31, 16, 16, 30, 16, 16, 16],
  G: [14, 17, 16, 23, 17, 17, 15],
  H: [17, 17, 17, 31, 17, 17, 17],
  I: [14, 4, 4, 4, 4, 4, 14],
  J: [7, 2, 2, 2, 2, 18, 12],
  K: [17, 18, 20, 24, 20, 18, 17],
  L: [16, 16, 16, 16, 16, 16, 31],
  M: [17, 27, 21, 21, 17, 17, 17],
  N: [17, 17, 25, 21, 19, 17, 17],
  O: [14, 17, 17, 17, 17, 17, 14],
  P: [30, 17, 17, 30, 16, 16, 16],
  Q: [14, 17, 17, 17, 21, 18, 13],
  R: [30, 17, 17, 30, 20, 18, 17],
  S: [15, 16, 16, 14, 1, 1, 30],
  T: [31, 4, 4, 4, 4, 4, 4],
  U: [17, 17, 17, 17, 17, 17, 14],
  V: [17, 17, 17, 17, 17, 10, 4],
  W: [17, 17, 17, 21, 21, 21, 10],
  X: [17, 17, 10, 4, 10, 17, 17],
  Y: [17, 17, 10, 4, 4, 4, 4],
  Z: [31, 1, 2, 4, 8, 16, 31],
  "0": [14, 17, 19, 21, 25, 17, 14],
  "1": [4, 12, 4, 4, 4, 4, 14],
  "2": [14, 17, 1, 2, 4, 8, 31],
  "3": [31, 2, 4, 2, 1, 17, 14],
  "4": [2, 6, 10, 18, 31, 2, 2],
  "5": [31, 16, 30, 1, 1, 17, 14],
  "6": [6, 8, 16, 30, 17, 17, 14],
  "7": [31, 1, 2, 4, 8, 8, 8],
  "8": [14, 17, 17, 14, 17, 17, 14],
  "9": [14, 17, 17, 15, 1, 2, 12],
  "&": [12, 18, 20, 8, 21, 18, 13],
  "'": [4, 4, 8, 0, 0, 0, 0],
  "-": [0, 0, 0, 31, 0, 0, 0],
  ".": [0, 0, 0, 0, 0, 12, 12],
  "!": [4, 4, 4, 4, 4, 0, 4],
};

/** A line of pixel letters as one path, centred on x = 0, its top at `y`. */
function pixelPath(line: string, y: number, P: number): string {
  const chars = [...line.toUpperCase().normalize("NFD").replace(/[̀-ͯ]/g, "")];
  const width = chars.reduce((a, ch) => a + (ch === " " ? 3 : 6), 0) - 1;
  let x0 = (-width * P) / 2;
  let d = "";
  for (const ch of chars) {
    if (ch === " ") {
      x0 += 3 * P;
      continue;
    }
    const g = PIXEL[ch] ?? PIXEL["-"];
    g.forEach((row, r) => {
      for (let col = 0; col < 5; col++)
        if ((row >> (4 - col)) & 1) d += `M${x0 + col * P} ${y + r * P}h${P}v${P}h${-P}Z`;
    });
    x0 += 6 * P;
  }
  return d;
}

/** The lettering styles added after the first five: each draws its own lines. */
function logoExtra(st: LogoStyle, L: string[], id: string, title: string, p: Palette): { defs: string; body: string } {
  const r = rng(seedOf(title) ^ 0x5bd1e995);
  const size = 120;
  let defs = "";
  let body = "";
  const text = (line: string, y: number, font: string, attrs: string, fs = size) =>
    `<text x="0" y="${y}" text-anchor="middle" font-family="${font}" font-size="${fs}" ${attrs}>${esc(line)}</text>`;
  switch (st) {
    case "pixel": {
      const P = 16;
      const c1 = mix(p.accent, "#ffffff", 0.55);
      const c2 = mix(p.accent, "#ff7a3a", 0.25);
      const c3 = mix(p.accent, "#d6455a", 0.55);
      defs += `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c1}"/><stop offset=".5" stop-color="${c1}"/><stop offset=".5" stop-color="${c2}"/><stop offset="1" stop-color="${c3}"/></linearGradient>`;
      L.forEach((line, i) => {
        const d = pixelPath(line, i * P * 9, P);
        body += `<path d="${d}" fill="#000" opacity=".6" transform="translate(${P * 0.6} ${P * 0.6})"/>`;
        body += `<path d="${d}" fill="url(#${id}f)" stroke="${mix(p.deep, "#000000", 0.5)}" stroke-width="${P * 0.55}" stroke-linejoin="miter" paint-order="stroke"/>`;
      });
      break;
    }
    case "neon": {
      const tube = p.accent === "#ffffff" || p.accent === "#fff8c0" ? "#ff4fd8" : p.accent;
      const font = "'Avenir Next', Futura, 'Trebuchet MS', sans-serif";
      defs += `<filter id="${id}n" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="9"/></filter>`;
      L.forEach((line, i) => {
        const y = i * size * 1.05;
        const a = `font-weight="600" fill="none" stroke-linejoin="round"`;
        body += text(line, y, font, `${a} stroke="${tube}" stroke-width="16" filter="url(#${id}n)" opacity=".9"`);
        body += text(line, y, font, `${a} stroke="${tube}" stroke-width="7"`);
        body += text(line, y, font, `${a} stroke="#ffffff" stroke-width="2.2"`);
      });
      const yl = (L.length - 1) * size * 1.05 + size * 0.28;
      body += `<path d="M${-size * 1.6} ${yl} L${size * 1.6} ${yl}" stroke="${tube}" stroke-width="16" filter="url(#${id}n)" opacity=".8"/><path d="M${-size * 1.6} ${yl} L${size * 1.6} ${yl}" stroke="${tube}" stroke-width="6" stroke-linecap="round"/><path d="M${-size * 1.6} ${yl} L${size * 1.6} ${yl}" stroke="#fff" stroke-width="2"/>`;
      break;
    }
    case "chrome": {
      const font = "Futura, 'Avenir Next', 'Century Gothic', 'Arial Black', sans-serif";
      defs += `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f4fbff"/><stop offset=".46" stop-color="#8ec0ec"/><stop offset=".5" stop-color="#2a1a3a"/><stop offset=".56" stop-color="#b8662e"/><stop offset=".82" stop-color="#ffd8a0"/><stop offset="1" stop-color="#ffffff"/></linearGradient>`;
      const outer = mix(p.accent, "#ff3c9a", 0.45);
      let t = "";
      L.forEach((line, i) => {
        const y = i * size * 0.98;
        const a = `font-weight="900" font-style="italic" letter-spacing="2" stroke-linejoin="round"`;
        t += text(line.toUpperCase(), y, font, `${a} fill="${outer}" stroke="${outer}" stroke-width="24"`);
        t += text(
          line.toUpperCase(),
          y,
          font,
          `${a} fill="url(#${id}f)" stroke="#120a24" stroke-width="9" paint-order="stroke"`,
        );
      });
      const sx = Math.min(4, L[0].length) * size * 0.3;
      const k = size * 0.32;
      t += `<path d="M${sx} ${-size * 0.95} l${k * 0.12} ${k * 0.88} l${k * 0.88} ${k * 0.12} l${-k * 0.88} ${k * 0.12} l${-k * 0.12} ${k * 0.88} l${-k * 0.12} ${-k * 0.88} l${-k * 0.88} ${-k * 0.12} l${k * 0.88} ${-k * 0.12} Z" fill="#ffffff"/>`;
      body += `<g transform="skewX(-8)">${t}</g>`;
      break;
    }
    case "brush": {
      const font = "'Brush Script MT', 'Snell Roundhand', 'Segoe Script', cursive";
      const fs = size * 1.35;
      defs += `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="${mix(p.accent, "#ffffff", 0.4)}"/></linearGradient>`;
      let t = "";
      L.forEach((line, i) => {
        const y = i * fs * 0.82;
        const a = `font-weight="normal" stroke-linejoin="round"`;
        t += text(
          line,
          y + 7,
          font,
          `${a} fill="${mix(p.deep, "#000000", 0.3)}" stroke="${mix(p.deep, "#000000", 0.3)}" stroke-width="10"`,
          fs,
        );
        t += text(
          line,
          y,
          font,
          `${a} fill="url(#${id}f)" stroke="${mix(p.deep, "#000000", 0.2)}" stroke-width="7" paint-order="stroke"`,
          fs,
        );
      });
      body += `<g transform="rotate(-6)">${t}</g>`;
      break;
    }
    case "horror": {
      const font = "Georgia, 'Times New Roman', serif";
      const c1 = p.accent;
      const c2 = mix(p.accent, p.deep, 0.6);
      defs += `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${mix(c1, "#ffffff", 0.3)}"/><stop offset="1" stop-color="${c2}"/></linearGradient>`;
      L.forEach((line, i) => {
        const y = i * size * 1.1;
        const half = line.length * size * 0.3;
        for (let k = 0; k < Math.max(3, Math.round(line.length * 0.6)); k++) {
          const x = (r() * 2 - 1) * half * 0.85;
          const l = size * (0.15 + r() * 0.4);
          const dw = size * (0.035 + r() * 0.03);
          body += `<rect x="${x - dw / 2}" y="${y - size * 0.08}" width="${dw}" height="${l}" fill="${c2}"/><circle cx="${x}" cy="${y - size * 0.08 + l}" r="${dw * 0.85}" fill="${c2}"/>`;
        }
        body += text(
          line.toUpperCase(),
          y,
          font,
          `font-weight="900" letter-spacing="4" fill="url(#${id}f)" stroke="#050a06" stroke-width="8" stroke-linejoin="round" paint-order="stroke" transform="rotate(${(r() - 0.5) * 3})"`,
        );
      });
      break;
    }
    case "banner": {
      const font = "Georgia, 'Times New Roman', serif";
      const band = mix(p.deep, "#b0302a", 0.6);
      const h = size * 0.95;
      const one = L.join(" ");
      body += `<path class="rib" data-k="tail" data-h="${h}" fill="${mix(band, "#000000", 0.35)}"/>`;
      body += `<path class="rib" data-k="band" data-h="${h}" fill="${band}" stroke="#e2b04a" stroke-width="5"/>`;
      body += text(
        one.toUpperCase(),
        0,
        font,
        `font-weight="900" letter-spacing="5" fill="#fff4d6" stroke="#2a0a06" stroke-width="5" paint-order="stroke"`,
        size * 0.62,
      );
      break;
    }
    default:
      break;
  }
  return { defs, body };
}

/** Two balanced lines for titles of two words or more. */
function lines(title: string): string[] {
  const words = title.split(" ");
  if (words.length < 2 || title.length < 9) return [title];
  let best = [title];
  let score = Infinity;
  for (let i = 1; i < words.length; i++) {
    const a = words.slice(0, i).join(" ");
    const b = words.slice(i).join(" ");
    const d = Math.abs(a.length - b.length);
    if (d < score) [best, score] = [[a, b], d];
  }
  return best;
}

type FirstStyle = "fantasy" | "arcade" | "cute" | "space" | "rally";
const isFirstStyle = (s: LogoStyle): s is FirstStyle => ["fantasy", "arcade", "cute", "space", "rally"].includes(s);

/** The logo as an SVG group drawn at a nominal size; the page fits it to its box (fit script). */
function logoGroup(title: string, look: Look, p: Palette): { defs: string; body: string } {
  const style = logoStyle(look, title);
  const L = lines(title);
  const id = `lg${seedOf(title) % 10000}`;
  const shadow = `<filter id="${id}s" x="-20%" y="-20%" width="140%" height="160%"><feDropShadow dx="0" dy="8" stdDeviation="6" flood-color="#000" flood-opacity=".55"/></filter>`;
  if (!isFirstStyle(style)) {
    const x = logoExtra(style, L, id, title, p);
    return { defs: x.defs + shadow, body: `<g filter="url(#${id}s)">${x.body}</g>` };
  }
  const st: FirstStyle = style;
  const F: Record<FirstStyle, string> = {
    fantasy: "Georgia, 'Times New Roman', serif",
    arcade: "Impact, 'Arial Black', 'Helvetica Neue', sans-serif",
    cute: "'Arial Rounded MT Bold', 'Chalkboard SE', 'Trebuchet MS', sans-serif",
    space: "Futura, 'Avenir Next', 'Century Gothic', sans-serif",
    rally: "Impact, 'Arial Black', sans-serif",
  };
  const fill: Record<FirstStyle, string> = {
    fantasy: `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff4c2"/><stop offset=".5" stop-color="#e2b04a"/><stop offset=".52" stop-color="#b9822a"/><stop offset="1" stop-color="#f3d27a"/></linearGradient>`,
    arcade: `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".48" stop-color="#bcd7ff"/><stop offset=".5" stop-color="#2a3a6a"/><stop offset=".75" stop-color="#6a8ad0"/><stop offset="1" stop-color="#ffffff"/></linearGradient>`,
    cute: `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${mix(p.accent, "#ffffff", 0.3)}"/><stop offset="1" stop-color="${mix(p.bottom, "#ff7a3a", 0.5)}"/></linearGradient>`,
    space: `<linearGradient id="${id}f" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".5" stop-color="${mix(p.accent, "#ffffff", 0.4)}"/><stop offset="1" stop-color="${p.accent}"/></linearGradient>`,
    rally: `<linearGradient id="${id}f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff36a"/><stop offset=".55" stop-color="#ffb000"/><stop offset="1" stop-color="#ff5a1f"/></linearGradient>`,
  };
  const stroke: Record<FirstStyle, [string, number, string, number]> = {
    fantasy: ["#3a1f0a", 10, "#000000", 0],
    arcade: ["#0a0f2a", 14, "#ff3c6a", 26],
    cute: ["#ffffff", 16, mix(p.deep, "#000000", 0.4), 30],
    space: [mix(p.deep, "#000000", 0.5), 8, p.accent, 0],
    rally: ["#1a0a00", 14, "#ffffff", 24],
  };
  const upper = st !== "cute";
  const size = 120;
  const ls = st === "fantasy" ? 6 : st === "space" ? 10 : 0;
  const skew = st === "arcade" || st === "rally" ? -12 : 0;
  const [s1, w1, s2, w2] = stroke[st];
  const filter =
    `<filter id="${id}s" x="-20%" y="-20%" width="140%" height="160%"><feDropShadow dx="0" dy="8" stdDeviation="6" flood-color="#000" flood-opacity=".55"/></filter>` +
    `<filter id="${id}g" x="-30%" y="-50%" width="160%" height="200%"><feGaussianBlur stdDeviation="10"/></filter>`;
  let body = "";
  L.forEach((line, i) => {
    const txt = esc(upper ? line.toUpperCase() : line);
    const y = i * size * (st === "fantasy" ? 1.0 : 0.95);
    const fs = st === "fantasy" && i === 0 && L.length > 1 && line.length <= 4 ? size * 0.6 : size;
    const common = `x="0" y="${y}" text-anchor="middle" font-family="${F[st]}" font-size="${fs}" font-weight="900" letter-spacing="${ls}"`;
    let t = "";
    if (st === "space") t += `<text ${common} fill="${p.accent}" filter="url(#${id}g)" opacity=".8">${txt}</text>`;
    if (w2)
      t += `<text ${common} fill="${s2}" stroke="${s2}" stroke-width="${w2}" stroke-linejoin="round">${txt}</text>`;
    t += `<text ${common} fill="url(#${id}f)" stroke="${s1}" stroke-width="${w1}" stroke-linejoin="round" paint-order="stroke">${txt}</text>`;
    if (st === "cute") t = `<g transform="rotate(${i % 2 ? 2 : -2})">${t}</g>`;
    body += t;
  });
  if (st === "rally")
    for (let i = 0; i < 3; i++)
      body += `<rect x="${-size * 3.8 - i * 30}" y="${-size * 0.6 + i * size * 0.25}" width="${size * 1.2}" height="${size * 0.09}" rx="4" fill="#ffb000"/>`;
  if (st === "fantasy" && L.length === 1)
    body += `<path d="M${-size * 2} ${size * 0.25} L${size * 2} ${size * 0.25}" stroke="#e2b04a" stroke-width="5"/><path d="M0 ${size * 0.25} m-14 0 l14 -12 l14 12 l-14 12 Z" fill="#e2b04a" stroke="#3a1f0a" stroke-width="3"/>`;
  return {
    defs: fill[st] + filter,
    body: `<g filter="url(#${id}s)"><g transform="skewX(${skew})">${body}</g></g>`,
  };
}

/** Fits every `.fit` group into its `data-box` (x y w h) of the SVG, centred. */
const FIT = `<script>for(const r of document.querySelectorAll('.rib')){const t=r.parentNode.querySelector('text').getBBox();const h=+r.dataset.h;const x0=t.x-h*0.5,x1=t.x+t.width+h*0.5,y0=t.y+t.height/2-h/2,y1=y0+h;r.setAttribute('d',r.dataset.k==='band'?'M'+x0+' '+y0+'L'+x1+' '+y0+'L'+x1+' '+y1+'L'+x0+' '+y1+'Z':'M'+(x0-h*0.9)+' '+(y0+h*0.3)+'L'+(x0+h*0.4)+' '+(y0+h*0.3)+'L'+(x0+h*0.4)+' '+(y1+h*0.3)+'L'+(x0-h*0.9)+' '+(y1+h*0.3)+'L'+(x0-h*0.55)+' '+(y0+h*0.8)+'Z'+'M'+(x1+h*0.9)+' '+(y0+h*0.3)+'L'+(x1-h*0.4)+' '+(y0+h*0.3)+'L'+(x1-h*0.4)+' '+(y1+h*0.3)+'L'+(x1+h*0.9)+' '+(y1+h*0.3)+'L'+(x1+h*0.55)+' '+(y0+h*0.8)+'Z');}for(const g of document.querySelectorAll('.fit')){const[x,y,w,h]=g.dataset.box.split(' ').map(Number);const b=g.getBBox();const k=Math.min(w/b.width,h/b.height);g.setAttribute('transform','translate('+(x+w/2-(b.x+b.width/2)*k)+' '+(y+h/2-(b.y+b.height/2)*k)+') scale('+k+')');}</script>`;

/** The marquee: the logo alone on a transparent page of `w`×`h`. */
export function logoHtml(title: string, look: Look, w: number, h: number): string {
  const p = paletteOf(look, title);
  const g = logoGroup(title, look, p);
  return `<!doctype html><html><body style="margin:0;background:transparent"><svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs>${g.defs}</defs><g class="fit" data-box="${w * 0.04} ${h * 0.06} ${w * 0.92} ${h * 0.82}">${g.body}</g></svg>${FIT}</body></html>`;
}

/** Each system's box: a band with its name, in its own place, like the boxes of the time. */
const BANDS: Record<string, { at: "top" | "bottom" | "left" | "frame" | "none"; bg: string; fg: string }> = {
  snes: { at: "bottom", bg: "#d9d6d0", fg: "#3a3a46" },
  megadrive: { at: "top", bg: "#111111", fg: "#f2f2f2" },
  psx: { at: "left", bg: "#0c0c0f", fg: "#f2f2f2" },
  gba: { at: "top", bg: "#4b3d8f", fg: "#ffffff" },
  n64: { at: "frame", bg: "#161616", fg: "#f2f2f2" },
  arcade: { at: "bottom", bg: "#e8b91c", fg: "#1a1200" },
  ps2: { at: "left", bg: "#10163a", fg: "#e8ecff" },
  gc: { at: "top", bg: "#4a3f8f", fg: "#ffffff" },
  dreamcast: { at: "top", bg: "#f2f2f2", fg: "#e2501e" },
  /** PC games (stores): no band, the scene fills the box. */
  pc: { at: "none", bg: "#000000", fg: "#ffffff" },
};

/** The cover: the scene, the logo and the system band, as a page of `w`×`h`. */
export function coverHtml(title: string, look: Look, system: string, systemName: string, w: number, h: number): string {
  const p = paletteOf(look, title);
  const band = BANDS[system] ?? BANDS.snes;
  const bt = h * 0.065;
  let ax = 0;
  let ay = 0;
  let aw = w;
  let ah = h;
  if (band.at === "top") [ay, ah] = [bt, h - bt];
  if (band.at === "bottom") ah = h - bt;
  if (band.at === "left") [ax, aw] = [bt, w - bt];
  if (band.at === "frame") [ax, ay, aw, ah] = [w * 0.04, bt, w * 0.92, h - bt - w * 0.04];
  const scene = sceneSvg(title, look, Math.round(aw), Math.round(ah));
  const g = logoGroup(title, look, p);
  const top = ["sea", "road", "neon", "space", "underwater", "moonbase", "train", "farm"].includes(look.theme);
  const logoBox = top
    ? `${ax + aw * 0.07} ${ay + ah * 0.04} ${aw * 0.86} ${ah * 0.26}`
    : `${ax + aw * 0.07} ${ay + ah * 0.05} ${aw * 0.86} ${ah * 0.24}`;
  const label = esc(systemName.toUpperCase());
  const fontBand = "'Avenir Next','Helvetica Neue','Segoe UI',Arial,sans-serif";
  let bandSvg = "";
  if (band.at === "top" || band.at === "frame")
    bandSvg = `<rect x="0" y="0" width="${w}" height="${bt}" fill="${band.bg}"/><text x="${w * 0.05}" y="${bt * 0.66}" font-family="${fontBand}" font-weight="800" font-size="${bt * 0.42}" letter-spacing="3" fill="${band.fg}">${label}</text>`;
  if (band.at === "frame") bandSvg = `<rect width="${w}" height="${h}" fill="${band.bg}"/>` + bandSvg;
  if (band.at === "bottom")
    bandSvg = `<rect x="0" y="${h - bt}" width="${w}" height="${bt}" fill="${band.bg}"/><text x="${w * 0.05}" y="${h - bt * 0.34}" font-family="${fontBand}" font-weight="800" font-size="${bt * 0.42}" letter-spacing="3" fill="${band.fg}">${label}</text>`;
  if (band.at === "left")
    bandSvg = `<rect x="0" y="0" width="${bt}" height="${h}" fill="${band.bg}"/><text transform="translate(${bt * 0.66} ${h * 0.96}) rotate(-90)" font-family="${fontBand}" font-weight="800" font-size="${bt * 0.42}" letter-spacing="3" fill="${band.fg}">${label}</text>`;
  const sceneTag = scene.replace("<svg ", `<svg x="${ax}" y="${ay}" `);
  return `<!doctype html><html><body style="margin:0"><svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><defs>${g.defs}</defs>${bandSvg}${sceneTag}<g class="fit" data-box="${logoBox}">${g.body}</g></svg>${FIT}</body></html>`;
}

/** The backdrop (fanart): the same scene, wide, no text. */
export function fanartHtml(title: string, look: Look, w: number, h: number): string {
  return `<!doctype html><html><body style="margin:0">${sceneSvg(title, look, w, h)}</body></html>`;
}

// ---- screenshot ----------------------------------------------------------------------------

/** A pixel-art screen of the game's genre (320×240, drawn ×2), in the scene's colours. */
export function screenshotHtml(title: string, look: Look, w: number, h: number): string {
  const p = paletteOf(look, title);
  const data = JSON.stringify({ title, genre: look.genre, theme: look.theme, p, seed: seedOf(title) });
  return `<!doctype html><html><body style="margin:0;background:#000"><canvas id="c" width="320" height="240" style="width:${w}px;height:${h}px;image-rendering:pixelated"></canvas><script>(${drawScreen.toString()})(${data});</script></body></html>`;
}

// Runs in the page: keep it self-contained.
function drawScreen(d: { title: string; genre: string; theme: string; p: Palette; seed: number }): void {
  const cv = document.getElementById("c") as HTMLCanvasElement;
  const x = cv.getContext("2d")!;
  x.imageSmoothingEnabled = false;
  let s = d.seed >>> 0 || 1;
  const r = () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
  const W = 320;
  const H = 240;
  const p = d.p;
  const rect = (c: string, a: number, b: number, w: number, h: number) => {
    x.fillStyle = c;
    x.fillRect(Math.round(a), Math.round(b), Math.round(w), Math.round(h));
  };
  const text = (t: string, a: number, b: number, c = "#fff", size = 8, align: CanvasTextAlign = "left") => {
    x.font = `bold ${size}px monospace`;
    x.textAlign = align;
    x.fillStyle = "#000";
    x.fillText(t, a + 1, b + 1);
    x.fillStyle = c;
    x.fillText(t, a, b);
  };
  const sprite = (rows: string[], pal: Record<string, string>, a: number, b: number, k = 1, flip = false) => {
    rows.forEach((row, j) =>
      [...row].forEach((ch, i) => {
        if (ch !== "." && pal[ch]) rect(pal[ch], a + (flip ? row.length - 1 - i : i) * k, b + j * k, k, k);
      }),
    );
  };
  const skyBands = (top: string, bottom: string, y1: number) => {
    const n = 8;
    for (let i = 0; i < n; i++) {
      const t = i / (n - 1);
      const m = (a: string, b: string) => {
        const A = parseInt(a.slice(1), 16);
        const B = parseInt(b.slice(1), 16);
        const ch = (sh: number) => Math.round(((A >> sh) & 255) + (((B >> sh) & 255) - ((A >> sh) & 255)) * t);
        return `rgb(${ch(16)},${ch(8)},${ch(0)})`;
      };
      rect(m(top, bottom), 0, (y1 / n) * i, W, y1 / n + 1);
    }
  };
  const hill = (base: number, amp: number, col: string, freq: number, ph: number) => {
    for (let i = 0; i < W; i += 2) {
      const y = base - Math.abs(Math.sin(i * freq + ph)) * amp;
      rect(col, i, y, 2, H - y);
    }
  };
  const HERO = [
    "..rrrr..",
    ".rrrrrr.",
    ".ssbsbs.",
    ".ssssss.",
    "..ssss..",
    ".ccrrcc.",
    "cccrrccc",
    "ssccccss",
    "..cccc..",
    ".cc..cc.",
    ".kk..kk.",
  ];
  const heroPal = { r: "#d62839", s: "#f4c095", b: "#1a1a2a", c: "#3a6ea5", k: "#3a2a1a" };
  const scoreLine = (lbl: string, v: string) => text(`${lbl} ${v}`, 6, 12);

  if (d.genre === "Platform" || d.genre === "Action") {
    skyBands(p.top, p.bottom, 170);
    for (let i = 0; i < 4; i++) {
      const cx = r() * W;
      const cy = 20 + r() * 60;
      for (let k = 0; k < 4; k++) rect("#ffffff", cx + k * 6, cy - (k % 2) * 4, 14, 8);
    }
    hill(150, 40, p.far, 0.02, r() * 3);
    hill(175, 25, p.near, 0.035, r() * 3);
    const tile = (tx: number, ty: number) => {
      rect("#8a5a2a", tx, ty, 16, 16);
      rect("#6a4020", tx, ty + 12, 16, 4);
      rect("#4ab04a", tx, ty, 16, 4);
      rect("#2a8a3a", tx, ty + 4, 16, 1);
      rect("#a07040", tx + 3, ty + 7, 2, 2);
      rect("#a07040", tx + 10, ty + 9, 2, 2);
    };
    for (let tx = 0; tx < W; tx += 16) if (!(tx > 176 && tx < 224)) for (let ty = 208; ty < H; ty += 16) tile(tx, ty);
    for (let i = 0; i < 3; i++) for (let k = 0; k < 4; k++) tile(40 + i * 90 + k * 16, 150 - i * 20);
    for (let k = 0; k < 3; k++) {
      rect("#f4c430", 120 + k * 16, 112, 16, 16);
      rect("#b8860b", 120 + k * 16, 124, 16, 4);
      text("?", 128 + k * 16, 124, "#fff", 10, "center");
    }
    for (let i = 0; i < 6; i++) {
      rect("#ffd700", 60 + i * 14, 134 - Math.abs(Math.sin(i)) * 8, 6, 8);
      rect("#fff2a0", 61 + i * 14, 135 - Math.abs(Math.sin(i)) * 8, 2, 4);
    }
    sprite(HERO, heroPal, 84, 186, 2);
    sprite(
      ["..gggg..", ".gggggg.", "gwbggwbg", "gggggggg", ".gyyyyg.", "gg....gg"],
      { g: "#8a3ab9", w: "#fff", b: "#000", y: "#ffd28a" },
      240,
      196,
      2,
    );
    scoreLine("SCORE", "004250");
    text(`x ${String(10 + Math.floor(r() * 80))}`, 130, 12, "#ffd700");
    text(`WORLD ${1 + Math.floor(r() * 7)}-${1 + Math.floor(r() * 4)}`, 200, 12);
    text(`TIME ${200 + Math.floor(r() * 199)}`, 314, 12, "#fff", 8, "right");
  } else if (d.genre === "Racing") {
    const hz = 100;
    skyBands(p.top, p.bottom, hz);
    hill(hz, 18, p.far, 0.025, r() * 3);
    for (let y = hz; y < H; y++) {
      const t = (y - hz) / (H - hz);
      const half = 8 + t * 190;
      const cx = W / 2 + Math.pow(1 - t, 2) * 60;
      const stripe = Math.floor((1 / (t + 0.02)) * 2) % 2 === 0;
      rect(stripe ? p.near : mixC(p.near, "#000000", 0.2), 0, y, W, 1);
      rect(stripe ? "#e8e8e8" : "#d62839", cx - half - 10 * t - 2, y, 10 * t + 2, 1);
      rect(stripe ? "#e8e8e8" : "#d62839", cx + half, y, 10 * t + 2, 1);
      rect(stripe ? "#555560" : "#4a4a55", cx - half, y, half * 2, 1);
      if (stripe) rect("#f2f2f2", cx - 1 - t * 3, y, 2 + t * 6, 1);
    }
    const carS = [
      "....rrrrrrrr....",
      "...rbbbbbbbbr...",
      "..rbbbbbbbbbbr..",
      "rrrrrrrrrrrrrrrr",
      "rwwrrrrrrrrrrwwr",
      "rrrrrkkkkkrrrrrr",
      "kkkk........kkkk",
      "kkkk........kkkk",
    ];
    sprite(carS, { r: "#f2b134", b: "#203040", w: "#ff3030", k: "#111" }, 128, 196, 4);
    sprite(carS, { r: "#3a86ff", b: "#203040", w: "#ff3030", k: "#111" }, 184, 132, 2);
    sprite(carS, { r: "#e83f6f", b: "#203040", w: "#ff3030", k: "#111" }, 150, 112, 1);
    rect("rgba(0,0,0,.5)", 6, 6, 96, 28);
    text(`LAP 2/3`, 12, 18, "#fff");
    text(`POS ${2 + Math.floor(r() * 5)}/8`, 12, 29, "#ffd23f");
    text(`${180 + Math.floor(r() * 80)} km/h`, 314, 228, "#fff", 12, "right");
    text("01'23\"45", 314, 18, "#7ef9ff", 9, "right");
  } else if (d.genre === "Shoot'em up") {
    rect(mixC(p.top, "#000000", 0.4), 0, 0, W, H);
    for (let i = 0; i < 140; i++) rect(r() < 0.2 ? p.accent : "#ffffff", r() * W, r() * H, 1, r() < 0.1 ? 3 : 1);
    rect(p.far, 230, 30, 60, 60);
    x.globalAlpha = 0.35;
    rect(p.bottom, 236, 36, 30, 20);
    x.globalAlpha = 1;
    const ship = [
      "......ww......",
      ".....wccw.....",
      ".....wccw.....",
      "....wwbbww....",
      "...wwwbbwww...",
      "r.wwwwwwwwww.r",
      "rwwwwwwwwwwwwr",
      "rw.ww....ww.wr",
      "...oo....oo...",
      "...y......y...",
    ];
    sprite(ship, { w: "#e8ecf2", c: "#3ab0d8", b: "#2a3a6a", r: "#d62839", o: "#ff9f43", y: "#ffe07a" }, 146, 180, 2);
    for (let i = 0; i < 8; i++) {
      rect("#7ef9ff", 158, 170 - i * 18, 2, 8);
      rect("#7ef9ff", 166, 170 - i * 18, 2, 8);
    }
    const foe = ["k.kkkkkk.k", "kkgggggggk", ".kgwkkwgk.", "..kggggk..", "...k..k..."];
    for (let i = 0; i < 6; i++)
      sprite(foe, { k: "#5a1a6a", g: "#c03ab0", w: "#fff" }, 40 + i * 44, 40 + (i % 2) * 22, 2);
    for (let i = 0; i < 20; i++) {
      const bx = 60 + r() * 220;
      const by = 70 + r() * 100;
      rect("#ff4f6a", bx, by, 4, 4);
      rect("#ffe0e8", bx + 1, by + 1, 2, 2);
    }
    rect("#ffd23f", 120, 60, 10, 10);
    rect("#ff7a2a", 116, 56, 18, 2);
    scoreLine("1UP", "0128400");
    text("HI 0500000", 160, 12, "#ffd23f", 8, "center");
    for (let i = 0; i < 3; i++) sprite(["..w..", ".www.", "wwwww"], { w: "#e8ecf2" }, 290 + i * 8 - 20, 226, 1);
  } else if (d.genre === "Puzzle") {
    skyBands(p.top, p.bottom, H);
    const ox = 96;
    const oy = 14;
    rect("rgba(0,0,0,.6)", ox - 4, oy - 4, 10 * 12 + 8, 18 * 12 + 8);
    const cols = ["#ef476f", "#ffd166", "#06d6a0", "#118ab2", "#9b5de5", "#f78c6b"];
    const block = (bx: number, by: number, c: string) => {
      rect(c, ox + bx * 12, oy + by * 12, 12, 12);
      rect("rgba(255,255,255,.45)", ox + bx * 12, oy + by * 12, 12, 2);
      rect("rgba(255,255,255,.3)", ox + bx * 12, oy + by * 12, 2, 12);
      rect("rgba(0,0,0,.3)", ox + bx * 12, oy + by * 12 + 10, 12, 2);
    };
    for (let by = 10; by < 18; by++)
      for (let bx = 0; bx < 10; bx++)
        if (r() < 0.25 + (by - 10) * 0.1 && !(by === 17 && bx === 4))
          block(bx, by, cols[Math.floor(r() * cols.length)]);
    [
      [4, 3],
      [5, 3],
      [5, 4],
      [6, 4],
    ].forEach(([a, b]) => block(a, b, cols[2]));
    rect("rgba(0,0,0,.55)", 230, 20, 70, 60);
    text("NEXT", 265, 34, "#fff", 8, "center");
    [
      [0, 0],
      [1, 0],
      [2, 0],
      [1, 1],
    ].forEach(([a, b]) => {
      rect(cols[4], 245 + a * 12, 46 + b * 12, 12, 12);
      rect("rgba(255,255,255,.4)", 245 + a * 12, 46 + b * 12, 12, 2);
    });
    rect("rgba(0,0,0,.55)", 230, 92, 70, 80);
    text("SCORE", 238, 106);
    text(String(20000 + Math.floor(r() * 80000)), 238, 118, "#ffd166");
    text("LINES", 238, 136);
    text(String(30 + Math.floor(r() * 90)), 238, 148, "#06d6a0");
    text("LEVEL", 238, 162);
    rect("rgba(0,0,0,.55)", 16, 20, 66, 40);
    text(d.title.split(" ")[0].toUpperCase().slice(0, 9), 49, 36, "#fff", 8, "center");
    text("2P VS", 49, 50, "#ffd166", 8, "center");
  } else if (d.genre === "Fighting") {
    skyBands(p.top, p.bottom, 150);
    hill(150, 30, p.far, 0.02, r() * 3);
    for (let i = 0; i < 18; i++) rect(mixC(p.deep, "#000000", 0.2), i * 18, 120 + (i % 3) * 6, 14, 40);
    rect(p.near, 0, 160, W, 80);
    for (let i = 0; i < W; i += 20) rect(mixC(p.near, "#000000", 0.2), i, 160, 1, 80);
    rect("#000", 0, 196, W, 1);
    const fighter = (fx: number, c: string, skin: string, flip: boolean, punch: boolean) => {
      const f = flip ? -1 : 1;
      rect("rgba(0,0,0,.35)", fx - 18, 214, 36, 5);
      rect(c, fx - 9, 176, 7, 38);
      rect(c, fx + 2, 176, 7, 38);
      rect(c, fx - 11, 136, 22, 42);
      rect("#111", fx - 11, 172, 22, 5);
      rect(skin, fx - 7, 118, 14, 16);
      rect("#2a1a10", fx - 8, 114, 16, 6);
      rect("#d62839", fx - 8, 121, 16, 3);
      if (punch) {
        rect(skin, fx + f * 10 + (flip ? -26 : 0), 140, 26, 7);
        rect("#d62839", fx + f * 36 + (flip ? -8 : 0), 138, 8, 10);
      } else {
        rect(skin, fx + f * 8 + (flip ? -8 : 0), 140, 8, 20);
        rect("#d62839", fx + f * 8 + (flip ? -8 : 0), 130, 9, 10);
      }
    };
    fighter(130, "#f2f2f2", "#f4c095", false, true);
    fighter(190, "#3a6ea5", "#c68a5a", true, false);
    rect("#fff", 168, 128, 6, 6);
    rect("#ffd23f", 164, 132, 14, 2);
    rect("#000", 8, 8, 132, 12);
    rect("#ffd23f", 10, 10, 104, 8);
    rect("#000", 180, 8, 132, 12);
    rect("#ffd23f", 206, 10, 104, 8);
    rect("#d62839", 206, 10, 30, 8);
    text("99", 160, 20, "#fff", 12, "center");
    text("ROUND 2", 160, 66, "#ffd23f", 16, "center");
    text("1P", 10, 32);
    text("CPU", 310, 32, "#fff", 8, "right");
  } else if (d.genre === "Sports") {
    const snow = d.theme === "peaks" || d.theme === "winter";
    rect(snow ? "#eef4ff" : "#2a8a3a", 0, 0, W, H);
    if (!snow) for (let i = 0; i < 10; i++) rect(i % 2 ? "#2a8a3a" : "#33994a", 0, i * 24, W, 24);
    if (snow) {
      for (let i = 0; i < 30; i++) rect("#d0dcf0", r() * W, r() * H, 20 + r() * 30, 2);
      for (let k = 0; k < 6; k++) {
        const gx = 60 + (k % 2) * 160 + r() * 30;
        rect(k % 2 ? "#d62839" : "#118ab2", gx, 20 + k * 36, 4, 18);
      }
      sprite(HERO, heroPal, 150, 120, 2);
      rect("#ffd23f", 140, 142, 36, 4);
      text("GATE 7/12", 6, 12, "#1a2a4a");
      text("0:48.21", 314, 12, "#1a2a4a", 9, "right");
    } else {
      x.strokeStyle = "#fff";
      x.lineWidth = 2;
      x.strokeRect(10, 20, 300, 210);
      x.beginPath();
      x.moveTo(160, 20);
      x.lineTo(160, 230);
      x.stroke();
      x.beginPath();
      x.arc(160, 125, 28, 0, Math.PI * 2);
      x.stroke();
      x.strokeRect(10, 85, 36, 80);
      x.strokeRect(274, 85, 36, 80);
      for (let i = 0; i < 5; i++) {
        sprite(
          [".hh.", "rrrr", "rrrr", ".ss."],
          { h: "#2a1a10", r: "#d62839", s: "#111" },
          40 + r() * 110,
          40 + r() * 160,
          3,
        );
        sprite(
          [".hh.", "bbbb", "bbbb", ".ss."],
          { h: "#2a1a10", b: "#118ab2", s: "#111" },
          170 + r() * 110,
          40 + r() * 160,
          3,
        );
      }
      rect("#fff", 172, 120, 6, 6);
      rect("rgba(0,0,0,.6)", 110, 2, 100, 14);
      text(`RED ${Math.floor(r() * 4)} - ${Math.floor(r() * 4)} BLU`, 160, 12, "#fff", 8, "center");
    }
  } else {
    // Adventure, Action RPG, Strategy: a top-down map and a dialogue box.
    const T = 16;
    const GROUND: Record<string, string> = {
      desert: "#e0b070",
      peaks: "#eef4ff",
      ember: "#5a3a2a",
      sea: "#e8d39a",
      castle: "#6a8a5a",
      town: "#7ab04a",
      jungle: "#3a8a3a",
      underwater: "#d8c890",
      cave: "#5a4a5a",
      winter: "#eef4ff",
      factory: "#7a6a5a",
      fair: "#6aa04a",
      train: "#6a9a4a",
      swamp: "#3a5a3a",
      moonbase: "#9a9aa4",
      farm: "#c8b04a",
      valley: d.p.near.startsWith("#d") || d.p.near.startsWith("#c") ? "#c8a04a" : "#5aa04a",
    };
    const grass = GROUND[d.theme] ?? "#5aa04a";
    const grass2 = mixC(grass, "#000000", 0.12);
    for (let ty = 0; ty < 15; ty++)
      for (let tx = 0; tx < 20; tx++) {
        rect((tx + ty) % 2 ? grass : grass2, tx * T, ty * T, T, T);
        if (r() < 0.15) rect(mixC(grass, "#ffffff", 0.25), tx * T + 4 + r() * 8, ty * T + 4 + r() * 8, 2, 2);
      }
    const water = d.theme === "ember" ? "#ff6a2a" : "#3a7ad0";
    const rx = 10 + Math.floor(r() * 5);
    const rw = d.theme === "sea" ? 8 : 3;
    const ph = r() * 6;
    for (let ty = 0; ty < 15; ty++) {
      const wx = rx + Math.round(Math.sin(ty * 0.5 + ph) * 1.5);
      for (let k = 0; k < rw; k++) {
        rect(water, (wx + k) * T, ty * T, T, T);
        rect(mixC(water, "#ffffff", 0.4), (wx + k) * T + 3, ty * T + ((ty + k) % 4) * 4, 6, 1);
      }
    }
    const px = 3 + Math.floor(r() * 4);
    const py = 5 + Math.floor(r() * 3);
    const path = d.theme === "castle" ? "#9a9aa8" : d.theme === "peaks" ? "#c8d4e8" : "#c8a060";
    for (let ty = 0; ty < 15; ty++) rect(path, px * T, ty * T, T * 2, T);
    for (let tx = 0; tx < rx; tx++) rect(path, tx * T, py * T, T, T * 2);
    for (let i = 0; i < 18; i++) {
      const tx = Math.floor(r() * 20);
      const ty = Math.floor(r() * 9);
      if ((tx >= px && tx <= px + 1) || ty === py || ty === py + 1 || tx >= rx - 2) continue;
      const leaf = d.theme === "peaks" ? "#2a5a4a" : d.theme === "desert" ? "#5a8a3a" : "#2a6a2a";
      rect("#5a3a1a", tx * T + 6, ty * T + 10, 4, 6);
      rect(leaf, tx * T + 1, ty * T, 14, 12);
      rect(mixC(leaf, "#ffffff", 0.25), tx * T + 3, ty * T + 2, 5, 3);
    }
    const house = (hx: number, hy: number) => {
      rect("#e8dcc0", hx, hy + 12, 32, 20);
      rect("#b0413e", hx - 3, hy, 38, 14);
      rect("#7a2a2a", hx - 3, hy + 12, 38, 2);
      rect("#6a4020", hx + 13, hy + 20, 7, 12);
      rect("#ffd166", hx + 4, hy + 17, 6, 5);
    };
    const nh = d.theme === "town" ? 4 : d.theme === "peaks" || d.theme === "desert" ? 1 : 2;
    for (let i = 0; i < nh; i++)
      house((i % 2 ? px + 3 : Math.max(0, px - 3)) * T + (i > 1 ? T * 1.5 : 0), (i < 2 ? 1 : py + 3) * T + r() * 8);
    sprite(HERO, heroPal, px * T + 12, (py - 1) * T, 2);
    sprite(
      ["..pppp..", ".pppppp.", ".ssssss.", ".sbssbs.", "..ssss..", ".gggggg.", "gggggggg", "..g..g.."],
      { p: "#9b5de5", s: "#f4c095", b: "#1a1a2a", g: "#3a8a5a" },
      (px + 2) * T + 6,
      (py - 1) * T - 4,
      2,
    );
    if (d.genre === "Action RPG") {
      sprite(
        ["..kkkk..", ".kggggk.", "kgwgwggk", "kggggggk", ".kkkkkk."],
        { k: "#1a3a1a", g: "#7ac043", w: "#fff" },
        (px - 2) * T,
        (py + 3) * T,
        2,
      );
      rect("#ffffff", px * T + 30, (py - 1) * T + 12, 10, 3);
    }
    rect("#101830", 8, 172, 304, 60);
    x.strokeStyle = "#e8ecf2";
    x.lineWidth = 2;
    x.strokeRect(10, 174, 300, 56);
    const lines: Record<string, string[][]> = {
      Adventure: [
        ["The old keeper said the light", "went out the night you left.", "Will you climb the hill?"],
        ["A letter for you! It smells", "of salt and old paper...", "> READ IT    LATER"],
        ["Nobody crosses the river", "after dark. Nobody but you,", "it seems."],
        ["You found a SILVER KEY!", "It hums softly when you", "face the north."],
      ],
      "Action RPG": [
        ["Slime appeared!", "> ATTACK   MAGIC", "  ITEMS    RUN"],
        ["Your sword glows. EMBER", "STRIKE learned!", "ATK +4   SPD +1"],
        ["Three bandits block the road.", "> FIGHT    TALK", "  ITEMS    RUN"],
      ],
      Strategy: [
        ["Turn 4 - Blue army moves.", "Hold the bridge until dawn,", "commander."],
        ["Archers ready. Cavalry", "waits behind the hill.", "> ATTACK   WAIT"],
      ],
    };
    const pool = lines[d.genre] ?? lines.Adventure;
    pool[Math.floor(r() * pool.length)].forEach((l, i) => text(l, 20, 190 + i * 13, "#fff", 9));
    rect("rgba(0,0,0,.55)", 6, 4, 92, 16);
    for (let i = 0; i < 5; i++) rect(i < 4 ? "#ef476f" : "#5a2a3a", 10 + i * 12, 8, 9, 8);
    text(`G ${100 + Math.floor(r() * 900)}`, 314, 15, "#ffd166", 8, "right");
  }

  function mixC(a: string, b: string, t: number): string {
    const A = parseInt(a.slice(1), 16);
    const B = parseInt(b.slice(1), 16);
    const ch = (sh: number) => Math.round(((A >> sh) & 255) + (((B >> sh) & 255) - ((A >> sh) & 255)) * t);
    return `rgb(${ch(16)},${ch(8)},${ch(0)})`;
  }
}
