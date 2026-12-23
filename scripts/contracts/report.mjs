// The result of the contracts check, for the terminal and for the weekly issue.
import { TARGETS } from "./builds.mjs";

const where = (r) => (r.target ? TARGETS[r.target] : "every system");
const by = (rows, state) => rows.filter((r) => r.state === state);

export function summary(rows) {
  const lines = rows
    .filter((r) => r.state !== "checked")
    .map((r) => {
      const from = r.from && r.from !== r.version ? `${r.from} → ` : "";
      const more = r.missing.length ? `: ${r.missing.join(", ")}` : r.note ? `: ${r.note}` : "";
      const none = r.absent?.length ? ` (${r.absent.length} names not found)` : "";
      return `${r.state.padEnd(12)} ${r.app} ${where(r)} ${from}${r.version ?? ""}${none}${more}`;
    });
  const same = by(rows, "checked").length;
  return [...lines, `${rows.length} builds: ${same} already checked, ${by(rows, "broken").length} broken`].join("\n");
}

const table = (rows, last, cell) =>
  [
    `| App | System | Checked | New | ${last} |`,
    "| --- | --- | --- | --- | --- |",
    ...rows.map((r) => `| ${r.name} | ${where(r)} | ${r.from ?? "never"} | ${r.version ?? ""} | ${cell(r)} |`),
  ].join("\n");

/** The text of the weekly issue; empty when there is nothing to do: newer builds that hold need nobody. */
export function markdown(rows) {
  const broken = by(rows, "broken");
  const holds = [...by(rows, "holds"), ...by(rows, "new")];
  const unread = by(rows, "not read");
  const version = by(rows, "version only");
  if (!broken.length && !unread.length) return "";
  const out = [];
  if (broken.length)
    out.push(
      "## No longer what GameUnite expects",
      "GameUnite writes or calls these names, the checked version had them, the new one does not. Find what replaced each one in the app's source, change the adapter, then record the new version.",
      table(broken, "Gone", (r) => r.missing.map((m) => `\`${m}\``).join(", ")),
    );
  if (unread.length)
    out.push(
      "## Could not be read",
      table(unread, "Why", (r) => (r.note ?? "").replaceAll("|", "\\|")),
    );
  if (holds.length)
    out.push(
      "## Newer, and nothing GameUnite uses has gone",
      table(holds, "Names looked for and never found", (r) => String(r.absent?.length ?? 0)),
    );
  if (version.length)
    out.push(
      "## Newer, only the version is known",
      "Flatpaks are built from the same source as the Windows and macOS builds above. Legendary and gogdl unpack themselves in memory: try an install and a launch.",
      table(version, "", () => ""),
    );
  out.push(
    "## To close this",
    "`npm run contracts -- --accept` records the versions that hold. One that broke is recorded with its name, once the adapter is fixed: `npm run contracts -- --accept --app <id>`.",
  );
  return `${out.join("\n\n")}\n`;
}
