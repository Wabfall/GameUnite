// The "Apps" tab of the reference page: what GameUnite uses in each outside app, and the last build
// it was looked for in.
import { CHECKED } from "./sheets.mjs";

const SYSTEMS = {
  "windows-x64": "Windows",
  "macos-arm64": "macOS",
  "linux-x64": "Linux",
  "android-arm64": "Android",
};

const WORDS = {
  en: {
    lead: "GameUnite works with apps it does not control. Each week the newest build of an emulator is read: a name GameUnite uses and that is no longer in it opens an issue.",
    versions: "Last version read",
    app: "App",
    services: "Apps and services",
    uses: "What GameUnite uses in it",
    files: "Files",
    settings: "Settings",
    options: "Launch options",
    android: "Android",
    change: "If it changes",
    never: "Never downloaded: GameUnite only sets up the one already there.",
    version: "version only",
    cores: "RetroArch's cores",
  },
  fr: {
    lead: "GameUnite travaille avec des apps qu'il ne contrôle pas. Chaque semaine, la dernière version de chaque émulateur est lue : un nom que GameUnite utilise et qui n'y est plus ouvre un ticket.",
    versions: "Dernière version lue",
    app: "App",
    services: "Apps et services",
    uses: "Ce que GameUnite y utilise",
    files: "Fichiers",
    settings: "Réglages",
    options: "Options de lancement",
    android: "Android",
    change: "Si elle change",
    never: "Jamais téléchargée : GameUnite ne fait que régler celle qui est déjà là.",
    version: "version seule",
    cores: "Cœurs de RetroArch",
  },
};

/** RPCS3 names its builds after a commit. */
const short = (version) => version.replace(/^build-([0-9a-f]{8})[0-9a-f]*$/, "$1").replace(/^mame0?/, "0.");

export function appsTab({ lang, apps, contracts, checked, esc, rich }) {
  const w = WORDS[lang];
  const list = (names) => `<p class="names">${names.map((n) => `<code>${esc(n)}</code>`).join(" ")}</p>`;
  const contract = (id) => {
    const c = contracts[id];
    const part = (title, body) => (body ? `<h4>${title}</h4>${body}` : "");
    const settings = Object.values(c.settings ?? {})
      .flatMap(Object.entries)
      .map(([section, names]) => `${section ? `<p class="where">${esc(section)}</p>` : ""}${list(names)}`)
      .join("");
    const android = c.android ? [c.android.components[0], ...c.android.extras] : [];
    return `<details class="uses"><summary>${w.uses}</summary><div>${[
      part(w.files, c.files && list([...new Set(Object.values(c.files).flat())])),
      part(w.settings, settings),
      part(w.options, c.options && list(c.options)),
      part(w.android, android.length ? list(android) : ""),
    ].join("")}</div></details>`;
  };
  const cell = (c) => (c ? `${esc(short(c.version))}${c.contract ? "" : ` <small>${w.version}</small>`}` : "");
  const row = ([id, c]) => {
    const builds = checked[id];
    const systems = Object.keys(SYSTEMS);
    return `<tr id="c-${id}"><td><b>${esc(id === "retroarch-cores" ? w.cores : c.name)}</b>${contract(id)}</td>${
      builds
        ? systems.map((s) => `<td data-on="${SYSTEMS[s]}">${cell(builds[s])}</td>`).join("")
        : `<td colspan="${systems.length}">${w.never}</td>`
    }</tr>`;
  };
  const service = (a) => `<article class="app" id="a-${a.id}"><div><h3>${esc(a.name[lang])}</h3>
<p class="how">${CHECKED[a.checked][lang]}</p></div>
<div><p>${rich(a.uses[lang])}</p><p class="change"><b>${w.change}</b> ${rich(a.change[lang])}</p></div></article>`;
  return `<p class="rule">${w.lead}</p>
<h2>${w.versions}</h2>
<table class="stack builds"><thead><tr><th>${w.app}</th>${Object.values(SYSTEMS)
    .map((s) => `<th>${s}</th>`)
    .join("")}</tr></thead><tbody>
${Object.entries(contracts)
  .sort(([, a], [, b]) => a.name.localeCompare(b.name))
  .map(row)
  .join("\n")}
</tbody></table>
<h2>${w.services}</h2>
${apps.map(service).join("\n")}`;
}

export const APPS_CSS = `
.builds{table-layout:fixed;width:100%}.builds th:first-child{width:38%}.builds td{vertical-align:top;overflow-wrap:anywhere}.builds small{color:var(--dim);display:block}
.uses summary{color:var(--dim);cursor:pointer;min-height:32px;font-size:14px}.uses h4{margin:14px 0 4px}
.names{display:flex;flex-wrap:wrap;gap:4px 8px;margin:4px 0}.where{color:var(--dim);font-size:14px;margin:8px 0 0}
.app{display:grid;grid-template-columns:minmax(0,220px) minmax(0,1fr);gap:4px 28px;padding:18px 0;border-top:1px solid var(--up2)}
.app p{margin:0 0 8px}.app .how{color:var(--dim);font-size:14px}.change b{font-weight:600}
@media(max-width:760px){.app{grid-template-columns:minmax(0,1fr)}.builds td[data-on]:not(:empty)::before{content:attr(data-on) " ";color:var(--dim)}.builds td:empty{display:none}}
`;
