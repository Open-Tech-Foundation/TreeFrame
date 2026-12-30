// `tsr usage`: which of the compared features real templates use. Downloads
// the public templates of sources.json (each at a pinned commit, kept in
// target/usage/), counts, and writes counts.json. The templates themselves are
// other people's work and are not in this repository.
//
//   node usage.mjs                 count
//   node usage.mjs --find <dir>    choose sources.json anew, from the answers
//                                  of Sourcegraph's stream API in <dir>/<query>.sse
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { cases } from "../compare/cases.mjs";
import { detectors } from "./detectors.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const SOURCES = at("./sources.json");
const COUNTS = at("./counts.json");
const CACHE = at("../../target/usage/");
// What the templates are for, and the queries that find them.
export const KINDS = {
  cards: { title: "Social cards", queries: ["card1", "card2", "card3"] },
  documents: { title: "Invoices, reports, certificates", queries: ["docs1", "docs2", "docs4", "docs5", "docs6", "docs7"] },
  skills: { title: "Templates in agent skills", queries: ["skill1", "skill2"] },
};
const EACH = 100;
const hash = (s) => createHash("sha256").update(s).digest("hex");
const known = new Set(readFileSync(at("./properties.txt"), "utf8").split(/\s+/).filter(Boolean));
const kebab = (s) => s.replace(/^(Webkit|Moz)/, "-$1").replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

/// What a template says: `d` its declarations, one per line, `k` its classes
/// between spaces, `m` its source. What only an interactive page has is left
/// out: states, animations, and other widths than its own.
export function read(source) {
  const m = source.replace(/<!--[\s\S]*?-->/g, "").replace(/\/\*[\s\S]*?\*\//g, "");
  const html = /<style|style\s*=\s*"/.test(m);
  const css = [...m.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((x) => x[1]);
  css.push(...[...m.matchAll(/\bstyle\s*=\s*(?:"([^"]*)"|'([^']*)')/g)].map((x) => `x{${x[1] ?? x[2]}}`));
  // Blocks within blocks, such as @media: from the inside out.
  const blocks = css.join("\n").replace(/@(media|keyframes|supports)[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, (all, at) => (at === "media" && /^@media\s*(print|all|screen)?\s*\{/.test(all) ? all.slice(all.indexOf("{") + 1, -1) : ""));
  const lines = [];
  const rules = [];
  for (const [, selector, body] of blocks.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
    if (/:(hover|focus|active|disabled|checked)/.test(selector)) continue;
    rules.push(selector.trim());
    for (const one of body.split(";")) {
      const i = one.indexOf(":");
      if (i > 0) lines.push(`${one.slice(0, i).trim().toLowerCase()}: ${one.slice(i + 1).trim().replace(/\s+/g, " ")}`);
    }
  }
  // JSX: the CSS properties of object literals.
  if (!html || /style=\{\{/.test(m)) {
    for (const x of m.matchAll(/(?<![\w.])["']?([a-zA-Z]+)["']?\s*:\s*(?:"([^"\n]*)"|'([^'\n]*)'|`([^`]*)`|(-?[\d.]+)(?=\s*[,}\n]))/g)) {
      const name = kebab(x[1]);
      if (known.has(name)) lines.push(`${name}: ${(x[2] ?? x[3] ?? x[4] ?? x[5]).replace(/\s+/g, " ")}`);
    }
  }
  const classes = [...m.matchAll(/\b(?:class|className|tw)\s*=\s*\{?\s*(?:"([^"]*)"|'([^']*)'|`([^`]*)`)/g)].map((x) => x[1] ?? x[2] ?? x[3]).join(" ").split(/\s+/).filter((c) => c && !c.includes(":"));
  const tailwind = !css.length || /tailwind/i.test(m) ? classes : [];
  return { d: `\n${lines.filter((l) => known.has(l.split(":")[0]) || l.startsWith("--")).join("\n")}\n`, k: ` ${tailwind.join(" ")} `, m, rules: rules.join("\n") };
}

const size = (t) => t.d.split("\n").length - 2 + t.k.split(" ").length - 2;
// A whole document or a card, not a part of an app: nothing to click or fill in,
// few links,
// no framework's bindings, and not drawn by scripts.
const template = (source, t) => size(t) >= 15 && (source.match(/<a\s/gi)?.length ?? 0) <= 15 && (/<html/i.test(source) || /ImageResponse|satori/.test(source)) &&
  !/<(?:button|input|form|select|textarea|nav)[\s>]|onclick|onClick|\*ngIf|\sv-if|\[\w+\]="/.test(source) && !/<canvas|three\.js|gsap|<script[^>]*type="module"/i.test(source) && [...source.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].reduce((n, x) => n + x[1].length, 0) < 3000;

async function fetched({ repo, commit, path }) {
  const file = `${CACHE}${hash(`${repo} ${commit} ${path}`)}`;
  if (existsSync(file)) return readFileSync(file, "utf8");
  const url = `https://raw.githubusercontent.com/${repo}/${commit}/${path.split("/").map(encodeURIComponent).join("/")}`;
  for (let tries = 0; tries < 3; tries += 1) {
    const answer = await fetch(url, { signal: AbortSignal.timeout(15_000) }).catch(() => undefined);
    if (answer?.ok) {
      const text = await answer.text();
      writeFileSync(file, text);
      return text;
    }
    if (answer?.status === 404) return undefined;
  }
  return undefined;
}

async function all(list, work) {
  const out = [];
  let next = 0;
  await Promise.all(Array.from({ length: 16 }, async () => {
    while (next < list.length) {
      const i = next++;
      out[i] = await work(list[i]);
    }
  }));
  return out;
}

/// One file of each repository, in an order nobody chose: by the hash of its name.
async function find(dir) {
  const taken = new Set();
  const sources = {};
  for (const [kind, { queries }] of Object.entries(KINDS)) {
    const found = new Map();
    for (const q of queries) {
      for (const line of readFileSync(`${dir}/${q}.sse`, "utf8").split("\n")) {
        if (!line.startsWith("data: [")) continue;
        for (const f of JSON.parse(line.slice(6))) {
          if (f.repository?.startsWith("github.com/") && f.commit) found.set(`${f.repository}/${f.path}`, { repo: f.repository.slice(11), commit: f.commit, path: f.path });
        }
      }
    }
    const files = [...found.entries()].sort(([a], [b]) => (hash(a) < hash(b) ? -1 : 1)).map(([, f]) => f).filter((f) => !/(^|[/.])(tests?|e2e|fixtures?|vendor|node_modules|stories|layout_?tests|wpt|web-platform-tests|docs?|curlopt\w*|email[-_]?\w*|mail)([/.]|$)/i.test(f.path));
    const chosen = [];
    for (let i = 0; i < files.length && chosen.length < EACH; i += 100) {
      const some = files.slice(i, i + 100).filter((f) => !taken.has(f.repo));
      const texts = await all(some, fetched);
      some.forEach((f, j) => {
        if (chosen.length === EACH || !texts[j] || taken.has(f.repo) || !template(texts[j], read(texts[j]))) return;
        taken.add(f.repo);
        chosen.push(f);
      });
    }
    sources[kind] = chosen;
    console.log(kind, files.length, "files found,", sources[kind].length, "taken");
  }
  writeFileSync(SOURCES, `${JSON.stringify(sources, null, 1)}\n`);
}

async function count() {
  const sources = JSON.parse(readFileSync(SOURCES, "utf8"));
  const missing = cases.filter((c) => !(c.label in detectors)).map((c) => c.label);
  if (missing.length) throw new Error(`no detector for: ${missing.join(", ")}`);
  const kinds = {};
  // Of each template, the features it uses, by their place in `labels`.
  const labels = cases.map((c) => c.label).filter((l) => detectors[l]);
  const templates = [];
  const uses = Object.fromEntries(cases.map((c) => [c.label, {}]));
  for (const [kind, files] of Object.entries(sources)) {
    const texts = await all(files, fetched);
    if (texts.includes(undefined)) throw new Error(`${texts.filter((t) => t === undefined).length} of the ${kind} could not be downloaded`);
    const read_ = texts.map(read);
    kinds[kind] = files.length;
    for (const t of read_) templates.push(labels.flatMap((l, i) => (detectors[l](t) ? [i] : [])));
    for (const c of cases) uses[c.label][kind] = read_.filter((t) => detectors[c.label]?.(t)).length;
  }
  const date = new Date().toISOString().slice(0, 10);
  const lines = templates.map((t) => `  ${JSON.stringify(t)}`).join(",\n");
  writeFileSync(COUNTS, `{\n "date": "${date}",\n "kinds": ${JSON.stringify(kinds)},\n "labels": ${JSON.stringify(labels)},\n "templates": [\n${lines}\n ]\n}\n`);
  return { kinds, uses };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  mkdirSync(CACHE, { recursive: true });
  if (process.argv[2] === "--find") await find(process.argv[3]);
  const { kinds, uses } = await count();
  const total = Object.values(kinds).reduce((a, b) => a + b);
  const sum = (u) => Object.values(u).reduce((a, b) => a + b);
  for (const [label, u] of Object.entries(uses).sort((a, b) => sum(b[1]) - sum(a[1]))) console.log(String(sum(u)).padStart(4), Object.values(u).map((n) => String(n).padStart(4)).join(""), label);
  console.log(`of ${total} templates:`, kinds);
}
