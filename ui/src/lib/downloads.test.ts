import { describe, expect, it } from "vitest";
import type { Download } from "./bindings/Download";
import type { GameSummary } from "./bindings/GameSummary";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { RemoteDownload } from "./bindings/RemoteDownload";
import { hostDownload, hostDownloadPlace, missingSpace, overall, ringDash, statusLine, tileState } from "./downloads";
import { setLanguage } from "./i18n";

const game = (over: Partial<GameSummary> = {}): GameSummary => ({
  id: 1,
  systemId: "steam",
  systemName: "Steam",
  name: "Silksong",
  year: null,
  genre: null,
  rating: null,
  playersMax: null,
  favorite: false,
  lastPlayed: null,
  playtimeS: 0,
  playCount: 0,
  media: [],
  excerpt: null,
  hidden: false,
  installed: false,
  key: "steam:1",
  remoteHost: null,
  remoteAltHost: null,
  updateAvailable: false,
  remoteGame: null,
  ...over,
});

const remote = (over: Partial<RemoteDownload> = {}): RemoteDownload => ({
  key: "steam:1",
  name: "Silksong",
  backend: "steam",
  state: { kind: "running" },
  progress: { done: 1e9, total: 2e9, speedBps: null, etaS: null },
  addedAt: 0,
  finishedAt: null,
  update: false,
  game: null,
  ...over,
});

const host = (items: RemoteDownload[], over: Partial<HostDownloadsView> = {}): HostDownloadsView => ({
  host: "h1",
  name: "Salon",
  online: true,
  downloads: { items, completed: [] },
  ...over,
});

describe("downloads display", () => {
  const running: Download = {
    key: "steam:1",
    name: "Silksong",
    backend: "steam",
    state: { kind: "running" },
    progress: { done: 4.5e9, total: 7.2e9, speedBps: 38e6, etaS: 70 },
    addedAt: 0,
    finishedAt: null,
    update: false,
  };

  it("maps a game to its tile state", () => {
    expect(tileState({ installed: false }, undefined)).toBe("notInstalled");
    expect(tileState({ installed: false }, { ...running, state: { kind: "queued" } })).toBe("queued");
    expect(tileState({ installed: false }, running)).toBe("downloading");
    expect(tileState({ installed: true }, undefined)).toBe("installed");
  });

  it("draws the ring", () => {
    expect(ringDash(0.625, 33)).toEqual([130, 207]);
  });

  it("writes the status line in French", () => {
    setLanguage("fr");
    expect(statusLine(running)).toBe("4,5 / 7,2 Go · 38 Mo/s · 1 min");
    expect(
      statusLine({
        ...running,
        progress: { done: 0, total: null, speedBps: null, etaS: null },
        state: { kind: "waitingForClient" },
      }),
    ).toBe("Confirme dans Steam");
  });

  it("leaves the speed out where the line is short", () => {
    setLanguage("fr");
    expect(statusLine(running, false)).toBe("4,5 / 7,2 Go · 1 min");
  });

  it("writes the status line in English and German", () => {
    setLanguage("en");
    expect(statusLine(running)).toBe("4.5 / 7.2 GB · 38 MB/s · 1 min");
    setLanguage("de");
    expect(statusLine(running)).toBe("4,5 / 7,2 GB · 38 MB/s · 1 Min.");
  });

  it("computes the top bar ring over every running download", () => {
    expect(
      overall([
        running,
        {
          ...running,
          key: "epic:A",
          progress: { done: 0, total: 1e9, speedBps: null, etaS: null },
        },
      ]),
    ).toBeCloseTo(4.5e9 / 8.2e9);
  });
});

describe("host downloads", () => {
  it("matches a remote-only row by its host library row id", () => {
    const only = remote({ key: "steam:9", game: "42" });
    const g = game({ remoteHost: "h1", remoteGame: "42", key: "remote:h1:42" });
    expect(hostDownload(g, [host([only])])).toBe(only);
  });

  it("matches a local row with a remote alternative by its store key", () => {
    const copy = remote({ key: "steam:1", game: "7" });
    const g = game({ remoteAltHost: "h1", remoteHost: null, key: "steam:1" });
    expect(hostDownload(g, [host([copy])])).toBe(copy);
  });

  it("does not match when the host is offline", () => {
    const only = remote({ key: "steam:9", game: "42" });
    const g = game({ remoteHost: "h1", remoteGame: "42", key: "remote:h1:42" });
    expect(hostDownload(g, [host([only], { online: false })])).toBeUndefined();
  });

  it("gives the 1-based place of the item in its host queue", () => {
    const first = remote({ key: "steam:8", game: "41" });
    const second = remote({ key: "steam:9", game: "42" });
    const g = game({ remoteHost: "h1", remoteGame: "42", key: "remote:h1:42" });
    expect(hostDownloadPlace(g, [host([first, second])])).toBe(2);
    expect(hostDownloadPlace(game({ key: "epic:A" }), [host([first, second])])).toBe(0);
  });
});

describe("a drive that is full", () => {
  const full = {
    key: "epic:a",
    name: "Silksong",
    backend: "legendary",
    state: { kind: "failed", reason: "No space left on the drive" },
    progress: { done: 1e9, total: 10e9, speedBps: null, etaS: null },
    addedAt: 0,
    finishedAt: null,
    update: false,
  } satisfies Download;

  it("says how much is to free, and where", () => {
    const target = { size: 10e9, folder: "d:\\Jeux", free: 4e9 };
    expect(missingSpace(full, target)).toEqual({ bytes: 5e9, drive: "D:" });
    expect(missingSpace(full, { ...target, folder: "/home/games" })?.drive).toBe("/home/games");
  });

  it("says nothing of it once there is room, or when something else went wrong", () => {
    expect(missingSpace(full, { size: 10e9, folder: "D:\\", free: 40e9 })).toBeNull();
    const other = { ...full, state: { kind: "failed", reason: "exit 1" } } satisfies Download;
    expect(missingSpace(other, { size: 10e9, folder: "D:\\", free: 0 })).toBeNull();
  });
});
