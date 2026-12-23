// What a contract (catalog/contracts.json) asks an app to have, as names to look for in its files.

/** `profiles\*\button_a\default` -> `button_a`: Qt's own words and the numbers are not names. */
function key(name) {
  const parts = decodeURIComponent(name.replace(/%(?![0-9A-F]{2})/g, "%25"))
    .split("\\")
    .filter((p) => p !== "default" && p !== "*" && p !== "profiles");
  return parts.at(-1);
}

/** The names of a contract that a build for this target must have. */
export function names(contract, target) {
  const out = new Map();
  const add = (kind, name) => name && out.set(name, kind);
  if (target === "android-arm64") {
    // The first component is the one the catalogue installs; the others are older or paid builds.
    const [component] = contract.android?.components ?? [];
    if (component) {
      const [pkg, activity] = component.split("/");
      add("package", pkg);
      add("activity", activity.startsWith(".") ? pkg + activity : activity);
    }
    for (const a of contract.android?.actions ?? []) if (!a.startsWith("android.")) add("action", a);
    for (const e of contract.android?.extras ?? []) add("extra", e);
    return out;
  }
  for (const files of Object.values(contract.files ?? {}))
    // `{GAME}.ini` is made of a game's id. Of several places, the app has at least one.
    if (!files[0].includes("{")) add("file", [...new Set(files.map((f) => f.split("/").at(-1)))].join("|"));
  for (const sections of Object.values(contract.settings ?? {}))
    for (const [section, keys] of Object.entries(sections)) {
      for (const s of section.split(" › ")) if (s !== "*") add("section", key(s));
      for (const k of keys) add("setting", key(k));
    }
  for (const o of contract.options ?? []) add("option", o);
  return out;
}
