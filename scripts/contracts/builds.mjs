// The builds GameUnite works with, one per app and system: which version, and where it is.
import { json, text } from "./net.mjs";

export const TARGETS = {
  "windows-x64": "Windows",
  "macos-arm64": "macOS",
  "linux-x64": "Linux",
  "android-arm64": "Android",
};

const github = (url) => url?.match(/^https:\/\/github\.com\/([^/]+\/[^/]+)\//)?.[1];

/** A tag that moves with every build (`latest`, `continuous`): its date is the version. */
const ROLLING = /^(latest|continuous|nightly)$/;

function asset(release, pattern) {
  const found = release.assets.find((a) => pattern.test(a.name));
  if (!found) return null;
  return {
    version: ROLLING.test(release.tag_name) ? found.updated_at.slice(0, 10) : release.tag_name.replace(/^v/, ""),
    url: found.browser_download_url,
    sha256: found.digest?.replace("sha256:", ""),
    file: found.name,
  };
}

/** `flycast-2.7.apk` -> any version of the same file. */
function anyVersion(url, version) {
  const name = decodeURIComponent(url.split("/").at(-1));
  const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  // The commit in Vita3K's file names changes with the version.
  return new RegExp(
    `^${name
      .split(version)
      .map(escape)
      .join("[\\d.]+")
      .replace(/-[0-9a-f]{7,12}-/, "-[0-9a-f]{7,12}-")}$`,
  );
}

/** The newest official Android build. The catalogue names one APK, or only a store. */
async function android(entry, catalogue) {
  const { apk, fdroid } = entry;
  const repo = github(apk?.url);
  if (repo) {
    const release = await json(`https://api.github.com/repos/${repo}/releases/latest`);
    return asset(release, anyVersion(apk.url, apk.version));
  }
  if (apk) {
    // RetroArch: the same version as its Windows build, on the same site.
    const version = catalogue["windows-x64"]?.version ?? apk.version;
    return {
      version,
      url: apk.url.replaceAll(apk.version, version),
      sha256: version === apk.version ? apk.sha256 : undefined,
      file: `${fdroid}.apk`,
    };
  }
  if (fdroid) {
    const { packages, suggestedVersionCode } = await json(`https://f-droid.org/api/v1/packages/${fdroid}`);
    const build = packages.find((p) => p.versionCode === suggestedVersionCode) ?? packages[0];
    return {
      version: build.versionName,
      url: `https://f-droid.org/repo/${fdroid}_${build.versionCode}.apk`,
      file: `${fdroid}.apk`,
    };
  }
  return null;
}

/** DuckStation, Vita3K: the user downloads the file, from a page the catalogue names. */
async function guided(app) {
  const repo = github(app.downloadPage);
  if (!repo || !app.assetPattern) return null;
  const tag = app.downloadPage.match(/\/tag\/([^/]+)$/)?.[1];
  const release = await json(`https://api.github.com/repos/${repo}/releases/${tag ? `tags/${tag}` : "latest"}`);
  return asset(release, new RegExp(app.assetPattern));
}

async function flatpak(id) {
  const { releases } = await json(`https://flathub.org/api/v2/appstream/${id}`);
  return releases?.[0] ? { version: releases[0].version.replace(/^v/, ""), readable: false } : null;
}

/** `rpcs3-v0.0.44-20776-ffbb3493_win64.7z` -> `rpcs3-v#-#-#_win#.7z`: the same for every version. */
export const shape = (file) =>
  file
    .replace(/[0-9a-f]{7,}/g, "#")
    .replace(/\d+/g, "#")
    .replace(/#(\.#)+/g, "#");

/**
 * A file that was renamed: the refresh then keeps the last release that still has the old name, and
 * says nothing (Azahar's Windows build stayed three versions behind). The newer release, or null.
 */
async function overtaken(build) {
  const [, repo, tag] = build.url?.match(/^https:\/\/github\.com\/([^/]+\/[^/]+)\/releases\/download\/([^/]+)\//) ?? [];
  if (!repo || ROLLING.test(tag)) return null;
  const latest = await json(`https://api.github.com/repos/${repo}/releases/latest`);
  if (latest.tag_name === decodeURIComponent(tag)) return null;
  const same = latest.assets.some((a) => shape(a.name) === shape(build.file));
  return same ? null : latest.tag_name;
}

/** What is said of a build whose file was renamed, or null. */
export async function renamed(app, target, build) {
  const version = target === "android-arm64" ? null : await overtaken(build).catch(() => null);
  if (!version) return null;
  const note = `release ${version} has no file named like \`${build.file}\``;
  return { app: app.id, name: app.name, target, version, from: build.version, state: "not read", missing: [], note };
}

/** The cores whose options GameUnite writes: they have a contract of their own, apart from RetroArch. */
export const CORES = {
  id: "retroarch-cores",
  name: "RetroArch's cores",
  files: ["mednafen_psx_hw", "mupen64plus_next", "flycast", "ppsspp", "melondsds"].map((c) => `${c}_libretro.dll.zip`),
};
const BUILDBOT = "https://buildbot.libretro.com/nightly/windows/x86_64/latest/";

/** Cores are rebuilt every day and have no version: the newest one's date. */
async function cores() {
  const index = await text(`${BUILDBOT}.index-extended`);
  const dates = CORES.files.map((file) => {
    const line = index.split("\n").find((l) => l.endsWith(` ${file}`));
    if (!line) throw new Error(`${file} is no longer on the libretro buildbot`);
    return line.slice(0, 10);
  });
  return { version: dates.sort().at(-1), parts: CORES.files.map((file) => ({ url: BUILDBOT + file, file })) };
}

/**
 * The builds of one app of `catalog/emulators.json`. `readable: false`: only the version is known.
 * An app GameUnite never downloads (Switch emulators) has none here either.
 */
export async function builds(app) {
  if (app.policy === "configure-only") return {};
  // The same source on every system: one is enough.
  if (app.id === CORES.id) return { "windows-x64": await cores() };
  const out = {};
  const direct = (a) => a && { ...a, file: a.url.split("/").at(-1) };
  out["windows-x64"] = direct(app["windows-x64"]) ?? (app.policy === "guided" ? await guided(app) : null);
  out["macos-arm64"] = direct(app["macos-arm64"]);
  if (app["linux-x64"]?.flatpak) out["linux-x64"] = await flatpak(app["linux-x64"].flatpak);
  if (app["android-arm64"]) out["android-arm64"] = await android(app["android-arm64"], app);
  // One file that unpacks itself in memory: nothing to read in it.
  if (app.kind === "tool" && app["windows-x64"]?.archive === "exe" && app.id !== "apollo")
    out["windows-x64"].readable = false;
  return Object.fromEntries(Object.entries(out).filter(([, b]) => b));
}
