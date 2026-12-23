// Builds the reference page: every screen on every device, the feature sheets, the decisions and the
// devices, in one light static page.
//
//   npm run reference            (the gallery first: `npm run gallery`)
//   node scripts/reference/page.mjs [--lang en] [--gallery <folder>] [--out <folder>]
//
// `target/reference/index.html` opens straight from the disk. The pictures wait in `packs/`, one file
// per device and group, read when they come on screen: the page itself stays small.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { APPS_CSS, appsTab } from "./apps-tab.mjs";
import { LEVELS, readReference } from "./sheets.mjs";

const ROOT = join(import.meta.dirname, "..", "..");

const WORDS = {
  en: {
    title: "GameUnite reference",
    lead: "What the app shows, what it promises, and why it is so.",
    screens: "Screens",
    features: "Features",
    decisions: "Decisions",
    apps: "Apps",
    devices: "Devices",
    search: "Search",
    nothing: "Nothing matches.",
    promises: "Promises",
    outside: "Out of scope",
    depends: "Depends on",
    seen: "Screens",
    tested: (n) => `${n} automatic ${n > 1 ? "tests" : "test"}`,
    hand: "checked by hand",
    replaced: "Replaced by",
    replaces: "Replaces",
    close: "Close",
    previous: "Previous screen",
    next: "Next screen",
    device: "Device",
    level: "Support",
    rests: "What it rests on",
    count: (s, d) => `${s} screens on ${d} devices`,
    promised: (n, t) => `${n} promises, ${t} checked by a test`,
    decided: (n) => `${n} decisions`,
    absent: "Not on this device",
    rule: "A promise that does not hold is a bug. What is out of scope is not. When a sheet says nothing, the case is decided and written down.",
  },
  fr: {
    title: "Référence GameUnite",
    lead: "Ce que l'app montre, ce qu'elle promet, et pourquoi.",
    screens: "Écrans",
    features: "Fonctions",
    decisions: "Décisions",
    apps: "Apps",
    devices: "Appareils",
    search: "Chercher",
    nothing: "Rien ne correspond.",
    promises: "Promet",
    outside: "Hors cadre",
    depends: "Dépend de",
    seen: "Écrans",
    tested: (n) => `${n} ${n > 1 ? "tests automatiques" : "test automatique"}`,
    hand: "vérifié à la main",
    replaced: "Remplacée par",
    replaces: "Remplace",
    close: "Fermer",
    previous: "Écran précédent",
    next: "Écran suivant",
    device: "Appareil",
    level: "Niveau",
    rests: "Sur quoi ça repose",
    count: (s, d) => `${s} écrans sur ${d} appareils`,
    promised: (n, t) => `${n} promesses, dont ${t} vérifiées par un test`,
    decided: (n) => `${n} décisions`,
    absent: "N'existe pas sur cet appareil",
    rule: "Une promesse non tenue est un bug. Ce qui est hors cadre n'en est pas un. Quand une fiche ne dit rien, on tranche et on l'écrit.",
  },
};

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
/** `code`, [links](to.md) (their text only) and D12, which goes to its decision. */
const rich = (s) =>
  esc(s)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/\bD(\d+)\b/g, '<a href="#d-$1">D$1</a>');
const slug = (id) => id.replaceAll(".", "-");

export function packs(shots, screens, read) {
  const group = new Map(screens.map((s) => [s.id, s.group]));
  const all = new Map();
  for (const s of shots) {
    const name = `${s.device}-${group.get(s.screen)}`;
    all.set(name, { ...all.get(name), [slug(s.screen)]: read(s).toString("base64") });
  }
  return [...all].map(([name, images]) => ({
    name,
    // One picture per line: two versions of a pack can be compared.
    text: `pack(${JSON.stringify(name)}, {\n${Object.entries(images)
      .map(([id, b64]) => `${JSON.stringify(id)}: "${b64}"`)
      .join(",\n")}\n});\n`,
  }));
}

export function page({ lang, version, date, shots, screens, groups, devices, reference, contracts, checked }) {
  const w = WORDS[lang];
  const { features, decisions } = reference;
  const promises = features.flatMap((f) => f.promises);
  const link = (id) => `<a href="#s-${slug(id)}">${esc(screens.find((s) => s.id === id)?.title[lang] ?? id)}</a>`;
  const refs = (list) => (list.length ? ` <span class="refs">${list.map((d) => rich(d)).join(" ")}</span>` : "");

  const feature = (f) => `<details class="sheet" id="f-${f.id}">
<summary><h3>${esc(f.title[lang])}</h3><p>${rich(f.intro[lang])}</p></summary>
<div class="cols"><section><h4>${w.promises}</h4><ul>${f.promises
    .map(
      (p) =>
        `<li><p>${rich(p[lang])}${refs(p.decisions)}</p>${
          p.tests.length
            ? `<details class="tests"><summary>${w.tested(p.tests.length)}${p.hand.length ? `, ${w.hand}` : ""}</summary><ul>${p.tests
                .map((t) => `<li>${esc(t.name)}<br><code>${esc(t.file)}</code></li>`)
                .join("")}${p.hand.map((h) => `<li><code>${esc(h)}</code></li>`).join("")}</ul></details>`
            : `<p class="hand">${w.hand} : <code>${esc(p.hand.join(", "))}</code></p>`
        }</li>`,
    )
    .join("")}</ul></section>
<section><h4>${w.outside}</h4><ul>${f.outside.map((o) => `<li><p>${rich(o[lang])}${refs(o.decisions)}</p></li>`).join("")}</ul>
${f.depends.length ? `<h4>${w.depends}</h4><p>${f.depends.map((d) => `<a href="#a-${d}">${esc(reference.apps.find((a) => a.id === d)?.name[lang] ?? d)}</a>`).join(" ")}</p>` : ""}
<h4>${w.seen}</h4><p class="links">${f.screens.map(link).join(" ")}</p></section></div></details>`;

  const decision = (d) => `<article class="decision${d.replacedBy.length ? " old" : ""}" id="d-${d.id.slice(1)}">
<p class="when"><b>${d.id}</b> <time datetime="${d.date}">${new Date(`${d.date}T12:00:00Z`).toLocaleDateString(lang, { day: "numeric", month: "long", year: "numeric" })}</time></p>
<div><h3>${esc(d.title[lang])}</h3><p>${rich(d[lang])}</p>${[
    ...d.replacedBy.map((r) => `<p class="link">${w.replaced} ${rich(r)}</p>`),
    ...d.replaces.map((r) => `<p class="link">${w.replaces} ${rich(r)}</p>`),
  ].join("")}</div></article>`;

  const usedBy = (id) => features.filter((f) => f.screens.includes(id)).map((f) => [f.id, f.title[lang]]);
  const data = {
    words: { absent: w.absent },
    devices: devices.map((d) => ({ id: d.id, name: d.name[lang], w: d.width, h: d.height })),
    screens: screens.map((s) => ({
      id: slug(s.id),
      group: s.group,
      title: s.title[lang],
      file: [s.shows].flat().map((f) => `ui/src/${f}.svelte`),
      on: shots.filter((x) => x.screen === s.id).map((x) => x.device),
      features: usedBy(s.id),
    })),
  };

  return `<!DOCTYPE html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<title>${w.title}</title>
<meta name="claude:search" content="Living reference of GameUnite, a game launcher: pictures of every screen on TV, handheld, tablet and phone, feature sheets with promises and limits, a log of decisions and the supported devices. Browse by device, open a screen to compare its formats, search. Dark page with grids of screenshots. Also a UI gallery, a storybook, a spec.">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Inter+Tight:wght@600;700&family=Inter:wght@400;500;600&display=swap">
<style>
:root{color-scheme:dark;--bg:#0b0c10;--up:#15171d;--up2:#20232c;--ink:#f4f5f7;--dim:#a9adb8;--heart:#ff5a6e;--gut:max(16px,4vw)}
*{box-sizing:border-box;min-width:0}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.55 Inter,system-ui,sans-serif;font-variant-ligatures:no-contextual;overflow-x:clip}
h1,h2,h3{font-family:"Inter Tight",Inter,system-ui,sans-serif;line-height:1.1;margin:0;text-wrap:balance}
h1{font-size:clamp(32px,5vw,52px)}h2{font-size:26px}h3{font-size:19px}h4{margin:22px 0 6px;font-size:14px;color:var(--dim);font-weight:600}
p{margin:0}a{color:inherit;text-decoration-color:var(--heart);text-underline-offset:3px}
code{font:13px/1.5 ui-monospace,Menlo,monospace;color:var(--dim);overflow-wrap:anywhere}
button{font:inherit;color:inherit;background:none;border:0;cursor:pointer}
:focus-visible{outline:2px solid var(--ink);outline-offset:3px}
header{padding:clamp(28px,5vw,60px) var(--gut) 22px;display:grid;gap:10px}
header p{color:var(--dim);max-width:70ch}header .lead{color:var(--ink);font-size:19px}
nav{position:sticky;top:0;z-index:2;display:flex;flex-wrap:wrap;gap:6px 18px;align-items:center;padding:10px var(--gut);background:var(--bg);border-bottom:1px solid var(--up2)}
nav .tabs{display:flex;gap:4px;overflow-x:auto}
nav a{flex:none;padding:10px 14px;border-radius:99px;text-decoration:none;color:var(--dim);font-weight:600}
nav a[aria-current]{background:var(--ink);color:var(--bg)}
nav input{flex:1 1 180px;max-width:320px;margin-left:auto;min-height:44px;padding:0 16px;border:0;border-radius:99px;background:var(--up);color:var(--ink);font:inherit}
main{padding:24px var(--gut) 80px}main>section{display:grid;gap:14px}
[hidden]{display:none!important}
.pick{display:flex;gap:6px;overflow-x:auto;padding:4px 0}
.pick button{flex:none;min-height:44px;padding:0 16px;border-radius:99px;background:var(--up)}
.pick button[aria-pressed=true]{background:var(--heart);color:#14060a;font-weight:600}
.group{display:grid;gap:14px;padding-top:22px}
.grid{display:grid;gap:18px 14px;grid-template-columns:repeat(auto-fill,minmax(min(100%,var(--cell)),1fr))}
.shot{display:grid;gap:8px;padding:0;text-align:left;align-content:start;font-size:14px;line-height:1.35}
.frame{display:block;background:var(--up);border-radius:10px;overflow:hidden;width:100%}
.frame img{display:block;width:100%;height:100%}
.shot:hover .frame{outline:2px solid var(--dim)}
.sheet{background:var(--up);border-radius:14px}
.sheet>summary{padding:16px 20px;cursor:pointer;list-style:none;display:grid;gap:4px}.sheet>summary::-webkit-details-marker{display:none}
.sheet>summary p{color:var(--dim)}.sheet>.cols{display:grid;gap:0 40px;grid-template-columns:minmax(0,3fr) minmax(0,2fr);padding:0 20px 20px}
.cols ul{margin:0;padding:0;list-style:none;display:grid;gap:12px}
.tests summary,.hand{font-size:14px;color:var(--dim);cursor:pointer}.hand{cursor:auto}
.tests ul{padding:8px 0 4px 14px;gap:8px;font-size:14px}
.refs a,.link{font-size:14px;color:var(--dim)}.links{display:flex;flex-wrap:wrap;gap:4px 14px}
.rule{max-width:70ch}
.decision{display:grid;grid-template-columns:170px minmax(0,1fr);gap:6px 24px;padding:20px 0;border-top:1px solid var(--up2)}
.decision>div{display:grid;gap:6px;max-width:72ch}.when{color:var(--dim);font-size:14px}.when b{display:block;color:var(--ink);font-size:16px}
.old h3{text-decoration:line-through;text-decoration-color:var(--dim)}.old>div>p:not(.link){color:var(--dim)}
:target.decision{background:var(--up);border-radius:14px;padding-inline:16px}
table{border-collapse:collapse;width:100%}td,th{text-align:left;vertical-align:top;padding:12px 16px 12px 0;border-top:1px solid var(--up2)}th{color:var(--dim);font-weight:600;font-size:14px;border:0}
td:first-child{font-weight:600}
dialog{width:100%;max-width:none;height:100%;max-height:none;margin:0;padding:18px var(--gut) 40px;border:0;background:var(--bg);color:var(--ink);overflow-y:auto}
dialog::backdrop{background:var(--bg)}
dialog .bar{display:flex;gap:8px;align-items:center;margin-bottom:6px}dialog .bar h2{flex:1}
dialog .bar button{min-width:44px;min-height:44px;border-radius:99px;background:var(--up);padding:0 14px}
#all{display:flex;flex-wrap:wrap;gap:22px;margin-top:18px;align-items:flex-start}
#all figure{margin:0;display:grid;gap:8px;max-width:100%}#all figcaption{color:var(--dim);font-size:14px}
@media(max-width:760px){.sheet>.cols,.decision{grid-template-columns:minmax(0,1fr)}nav input{margin-left:0;max-width:none}
.stack thead{display:none}.stack tr{display:grid;padding:12px 0;border-top:1px solid var(--up2)}.stack td{border:0;padding:2px 0}}
${APPS_CSS}</style>
</head>
<body>
<header>
<h1>${w.title}</h1>
<p class="lead">${w.lead}</p>
<p>GameUnite ${esc(version)}, <time datetime="${date}">${new Date(`${date}T12:00:00Z`).toLocaleDateString(lang, { day: "numeric", month: "long", year: "numeric" })}</time>. ${w.count(screens.length, devices.length)}. ${w.promised(promises.length, promises.filter((p) => p.tests.length).length)}. ${w.decided(decisions.length)}.</p>
</header>
<nav>
<div class="tabs">${["screens", "features", "decisions", "apps", "devices"].map((t) => `<a href="#${t}">${w[t]}</a>`).join("")}</div>
<input id="find" type="search" placeholder="${w.search}" aria-label="${w.search}">
</nav>
<main>
<section id="tab-screens">
<div class="pick" role="group" aria-label="${w.device}">${devices.map((d) => `<button data-device="${d.id}">${esc(d.name[lang])}</button>`).join("")}</div>
${Object.entries(groups)
  .map(
    ([id, name]) => `<div class="group" data-group="${id}"><h2>${esc(name[lang])}</h2><div class="grid"></div></div>`,
  )
  .join("\n")}
</section>
<section id="tab-features"><p class="rule">${w.rule}</p>
${features.map(feature).join("\n")}
</section>
<section id="tab-decisions">
${[...decisions].reverse().map(decision).join("\n")}
</section>
<section id="tab-apps">
${appsTab({ lang, apps: reference.apps, contracts, checked, esc, rich })}
</section>
<section id="tab-devices">
<table class="stack"><thead><tr><th>${w.device}</th><th>${w.level}</th><th>${w.rests}</th></tr></thead><tbody>
${reference.devices.map((d) => `<tr><td>${esc(d.name[lang])}</td><td>${LEVELS[d.level][lang]}</td><td>${rich(d[lang])}</td></tr>`).join("\n")}
</tbody></table>
</section>
<p id="none" hidden>${w.nothing}</p>
</main>
<dialog id="screen"><div class="bar"><h2></h2><button id="prev" aria-label="${w.previous}">←</button><button id="next" aria-label="${w.next}">→</button><button id="close">${w.close}</button></div><p id="about"></p><div id="all"></div></dialog>
<script>
{
const DATA = ${JSON.stringify(data).replaceAll("<", "\\u003c")};
const $ = (s, from = document) => from.querySelector(s);
const $$ = (s, from = document) => [...from.querySelectorAll(s)];
const TABS = ["screens", "features", "decisions", "apps", "devices"];

// The pictures: a pack is read once, when one of its pictures comes on screen.
const loaded = {}, waiting = {};
window.pack = (name, images) => {
  loaded[name] = {};
  for (const [id, b64] of Object.entries(images))
    loaded[name][id] = URL.createObjectURL(new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], { type: "image/webp" }));
  for (const [id, img] of waiting[name] ?? []) img.src = loaded[name][id];
  delete waiting[name];
};
const picture = (img, device, screen) => {
  const name = device + "-" + screen.group;
  if (loaded[name]) { img.src = loaded[name][screen.id]; return; }
  if (!waiting[name]) {
    waiting[name] = [];
    const s = document.createElement("script");
    s.src = "packs/" + name + ".js";
    document.head.append(s);
  }
  waiting[name].push([screen.id, img]);
};
const seen = new IntersectionObserver((list) => {
  for (const e of list) if (e.isIntersecting) { seen.unobserve(e.target); picture(e.target, e.target.dataset.device, DATA.screens.find((s) => s.id === e.target.dataset.screen)); }
}, { rootMargin: "300px" });

const keep = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { return null; } };
let device = DATA.devices.find((d) => d.id === keep("device")) ?? DATA.devices[0];
let query = "";
const plain = (s) => s.normalize("NFD").replace(/[\\u0300-\\u036f]/g, "").toLowerCase();
const match = (text) => plain(text).includes(query);

function frame(d, screen) {
  const f = document.createElement("span");
  f.className = "frame";
  f.style.aspectRatio = d.w + "/" + d.h;
  const img = document.createElement("img");
  img.alt = screen.title + ", " + d.name;
  img.dataset.device = d.id;
  img.dataset.screen = screen.id;
  f.append(img);
  seen.observe(img);
  return f;
}
function draw() {
  for (const b of $$("[data-device]", $(".pick"))) b.setAttribute("aria-pressed", b.dataset.device === device.id);
  let n = 0;
  for (const g of $$(".group")) {
    const list = DATA.screens.filter((s) => s.group === g.dataset.group && s.on.includes(device.id) && match(s.title + " " + s.id + " " + s.file.join(" ")));
    n += list.length;
    g.hidden = !list.length;
    const grid = $(".grid", g);
    grid.style.setProperty("--cell", device.h > device.w ? "150px" : "270px");
    grid.replaceChildren(...list.map((s) => {
      const b = document.createElement("button");
      b.className = "shot";
      b.append(frame(device, s), s.title);
      b.onclick = () => { location.hash = "s-" + s.id; };
      return b;
    }));
  }
  return n;
}
function filter(tab) {
  let n = 0;
  if (tab === "screens") n = draw();
  else for (const e of $$(".sheet, .decision, .app, tbody tr", $("#tab-" + tab))) { e.hidden = !match(e.textContent); if (!e.hidden) n++; }
  $("#none").hidden = n > 0;
}

const dialog = $("#screen");
let shown = null;
function show(screen) {
  shown = screen;
  $("h2", dialog).textContent = screen.title;
  const about = $("#about");
  about.replaceChildren();
  for (const [id, title] of screen.features) {
    const a = document.createElement("a");
    a.href = "#f-" + id;
    a.textContent = title;
    about.append(a, " ");
  }
  const code = document.createElement("code");
  code.textContent = screen.file.join(", ");
  about.append(code);
  $("#all").replaceChildren(...DATA.devices.filter((d) => screen.on.includes(d.id)).map((d) => {
    const fig = document.createElement("figure");
    const cap = document.createElement("figcaption");
    cap.textContent = d.name + ", " + d.w + " × " + d.h;
    fig.style.order = d === DATA.devices[0] ? 0 : d.h > d.w ? 1 : 2; // the phone fits beside the TV
    fig.style.width = Math.min(d.w, d.h > d.w ? 340 : 760) + "px";
    fig.append(frame(d, screen), cap);
    return fig;
  }));
  if (!dialog.open) dialog.showModal();
  dialog.scrollTop = 0;
}
const step = (by) => {
  const list = DATA.screens.filter((s) => s.on.includes(device.id) || s === shown);
  const s = list[(list.indexOf(shown) + by + list.length) % list.length];
  history.replaceState(null, "", "#s-" + s.id);
  show(s);
};

let tab = "screens";
function route() {
  const hash = location.hash.slice(1);
  const screen = hash.startsWith("s-") && DATA.screens.find((s) => s.id === hash.slice(2));
  tab = TABS.includes(hash) ? hash : hash.startsWith("f-") ? "features" : hash.startsWith("d-") ? "decisions" : /^[ac]-/.test(hash) ? "apps" : "screens";
  for (const t of TABS) $("#tab-" + t).hidden = t !== tab;
  for (const a of $$("nav a")) a.toggleAttribute("aria-current", a.hash === "#" + tab);
  if (!screen && dialog.open) dialog.close();
  if (!TABS.includes(hash) && hash && !screen) { query = ""; $("#find").value = ""; }
  filter(tab);
  if (screen) show(screen);
  else if (TABS.includes(hash) || !hash) scrollTo(0, Math.min(scrollY, $("header").offsetHeight));
  else {
    const at = document.getElementById(hash);
    if (at?.matches("details")) at.open = true;
    // Below the bar, which has two rows on a phone.
    document.documentElement.style.scrollPaddingTop = $("nav").offsetHeight + 8 + "px";
    at?.scrollIntoView();
  }
}
for (const b of $$("[data-device]", $(".pick"))) b.onclick = () => { device = DATA.devices.find((d) => d.id === b.dataset.device); keep("device", device.id); draw(); };
$("#find").oninput = (e) => { query = plain(e.target.value.trim()); filter(tab); };
$("#prev").onclick = () => step(-1);
$("#next").onclick = () => step(1);
const leave = () => { location.hash = "screens"; };
$("#close").onclick = leave;
dialog.oncancel = (e) => { e.preventDefault(); leave(); };
dialog.onkeydown = (e) => { if (e.key === "ArrowLeft") step(-1); if (e.key === "ArrowRight") step(1); };
addEventListener("hashchange", route);
route();
}
</script>
</body>
</html>
`;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const option = (name, otherwise) => {
    const i = process.argv.indexOf(`--${name}`);
    return i < 0 ? otherwise : process.argv[i + 1];
  };
  const { SCREENS, GROUPS } = await import("../../e2e/gallery/screens.ts");
  const { DEVICES } = await import("../../e2e/gallery/devices.ts");
  const gallery = resolve(option("gallery", join(ROOT, "target", "gallery")));
  const out = resolve(option("out", join(ROOT, "target", "reference")));
  const { shots } = JSON.parse(readFileSync(join(gallery, "shots.json"), "utf8"));
  const list = packs(shots, SCREENS, (s) => readFileSync(join(gallery, "shots", s.device, `${s.screen}.webp`)));
  rmSync(join(out, "packs"), { recursive: true, force: true });
  mkdirSync(join(out, "packs"), { recursive: true });
  for (const p of list) writeFileSync(join(out, "packs", `${p.name}.js`), p.text);
  const html = page({
    lang: option("lang", "fr"),
    version: JSON.parse(readFileSync(join(ROOT, "src-tauri", "tauri.conf.json"), "utf8")).version,
    date: option("date", new Date().toLocaleDateString("sv")),
    shots,
    screens: SCREENS,
    groups: GROUPS,
    devices: DEVICES,
    reference: readReference(ROOT),
    contracts: JSON.parse(readFileSync(join(ROOT, "catalog", "contracts.json"), "utf8")).apps,
    checked: JSON.parse(readFileSync(join(ROOT, "catalog", "checked.json"), "utf8")),
  });
  writeFileSync(join(out, "index.html"), html);
  const size = list.reduce((n, p) => n + p.text.length, html.length);
  console.log(
    `${join(out, "index.html")}: ${Math.round(html.length / 1024)} KB, ${list.length} packs, ${(size / 1e6).toFixed(1)} MB in all`,
  );
}
