// Unpacks a build and finds what to read in it: the program itself, without its libraries (Qt
// alone has every word). Files are read, never run.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, rmSync, statSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { CORES } from "./builds.mjs";

const SEVEN_ZIP = ["7zz", "7z"].find((name) => {
  try {
    execFileSync(name, ["i"], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
});

function extract(archive, into) {
  if (!SEVEN_ZIP) throw new Error("7-Zip is needed (brew install sevenzip, apt install 7zip)");
  mkdirSync(into, { recursive: true });
  try {
    execFileSync(SEVEN_ZIP, ["x", "-y", "-bd", `-o${into}`, archive], { stdio: ["ignore", "ignore", "pipe"] });
  } catch (e) {
    // Disk images hold links that 7-Zip refuses to create, and says so with an error: what counts
    // is whether the program is there, which the caller looks at.
    if (!readdirSync(into).length) throw new Error(`cannot open ${basename(archive)}: ${e.stderr}`);
  }
}

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : e.isFile() ? [join(dir, e.name)] : [],
  );

const size = (file) => statSync(file).size;

/** Where the program of this build is: `[]` when it is not where GameUnite looks for it. */
function programs(app, target, build, dir) {
  if (target === "android-arm64")
    return walk(dir).filter((f) => /(AndroidManifest\.xml|classes\d*\.dex|lib\/arm64-v8a\/[^/]+\.so)$/.test(f));
  if (target === "macos-arm64") {
    const bin = walk(dir).filter((f) => f.includes(`/${build.app}/Contents/MacOS/`));
    return bin;
  }
  if (app.id === CORES.id) return walk(dir).filter((f) => f.endsWith("_libretro.dll"));
  if (app.id === "apollo") return walk(dir).filter((f) => /\/(apollo|sunshine)\.exe$/i.test(f));
  if (build.exe) {
    // Azahar's archive separates its folders with `\\`, which 7-Zip keeps in the names here.
    const wanted = join(dir, build.root ?? "", build.exe);
    return walk(dir).filter((f) => f.replaceAll("\\", "/") === wanted);
  }
  return walk(dir)
    .filter((f) => basename(f).toLowerCase().startsWith(app.id) && f.toLowerCase().endsWith(".exe"))
    .sort((a, b) => size(b) - size(a))
    .slice(0, 1);
}

export function unpack(app, target, build, archive) {
  const dir = join(dirname(archive), build.parts ? `${basename(archive)}.files` : "files");
  if (!existsSync(dir)) {
    const part = `${dir}.part`;
    rmSync(part, { recursive: true, force: true });
    extract(archive, part);
    // A `.tar.xz` gives a `.tar`.
    const inner = readdirSync(part);
    if (inner.length === 1 && inner[0].endsWith(".tar")) {
      extract(join(part, inner[0]), dir);
      rmSync(part, { recursive: true });
    } else execFileSync("mv", [part, dir]);
  }
  return programs(app, target, build, dir);
}
