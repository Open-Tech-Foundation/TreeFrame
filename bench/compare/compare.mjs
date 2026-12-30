// `tsr compare`: draws every feature of cases.mjs with TreeFrame, Takumi,
// Satori and Chrome, holds each picture to Chrome's, and writes what came out
// to results.json, COMPARISON.md and the README's table. No result in them is
// written by hand.
//
//   node compare.mjs           draw everything, then write both
//   node compare.mjs --write   write the report and the table from results.json
//   node compare.mjs --check   fail if they are not what results.json gives
//
// Needs Chrome or Chromium (CHROME says where). The pictures stay in
// target/compare/, with an index.html that shows them side by side.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { deflateSync, inflateSync } from "node:zlib";
import { cases, mistakes } from "./cases.mjs";
import { detectors } from "../usage/detectors.mjs";
import { KINDS } from "../usage/usage.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const OUT = at("../../target/compare/");
const RESULTS = at("./results.json");
const REPORT = at("./COMPARISON.md");
const README = at("../../README.md");
const [W, H] = [240, 160];
const ENGINES = ["treeframe", "takumi", "satori"];
// A pixel is wrong when nothing within one pixel of it in the other picture
// is this close to it, in any channel of 255.
const NEAR = 24;
// A picture matches when at most this percentage of its pixels is wrong:
// letters' soft edges differ a little between any two rasterisers.
const MATCH = 0.3;

const files = (family, script, weight) => at(`../node_modules/@fontsource/${family}/files/${family}-${script}-${weight}-normal.woff`);
const FONTS = [
  ["Noto Sans", 400, files("noto-sans", "latin", 400)],
  ["Noto Sans", 700, files("noto-sans", "latin", 700)],
  ["Noto Sans Greek", 400, files("noto-sans", "greek", 400)],
  ["Noto Naskh Arabic", 400, files("noto-naskh-arabic", "arabic", 400)],
  ["Noto Sans Hebrew", 400, files("noto-sans-hebrew", "hebrew", 400)],
  ["Noto Sans Devanagari", 400, files("noto-sans", "devanagari", 400)],
  ["Noto Sans Thai", 400, files("noto-sans-thai", "thai", 400)],
  ["Noto Color Emoji", 400, files("noto-color-emoji", "emoji", 400)],
];
const IMAGES = Object.fromEntries(["img", "mask"].map((k) => [k, at(`./${k}.png`)]));
const DATA = Object.fromEntries(Object.entries(IMAGES).map(([k, f]) => [k, `data:image/png;base64,${readFileSync(f).toString("base64")}`]));
const urls = (v) => (typeof v === "string" ? v.replace(/url\((img|mask)\)/g, (_, k) => `url(${DATA[k]})`) : v);

// Every picture to draw: each case with its feature, and (`-`) without it.
// Chrome also draws the rules it breaks, as written (`!`), and what a
// specification allows besides (`+`).
const jobs = (engine) => cases.flatMap((c) => [
  [c.id, (engine === "chrome" && c.spec?.drawn) || (c.spelled[engine] ?? c.tree)],
  [`${c.id}-`, c.without],
  ...(engine === "chrome" ? [...(c.spec ? [[`${c.id}!`, c.tree]] : []), ...c.also.map((tree, i) => [`${c.id}+${i}`, tree])] : []),
]).concat(engine === "chrome" ? [] : mistakes.map(([, tree], i) => [`mistake-${i}`, tree]));

// ---------------------------------------------------------------- the engines

function element(node) {
  if (node.type === "#text") return node.text;
  const { type, style, children = [], ...props } = node;
  if (props.src) props.src = DATA[props.src] ?? props.src;
  if (style) props.style = Object.fromEntries(Object.entries(style).map(([k, v]) => [k, urls(v)]));
  const inner = children.map(element);
  if (inner.length) props.children = inner.length === 1 ? inner[0] : inner;
  return { type, key: null, props };
}

const fonts = () => FONTS.map(([name, weight, file]) => ({ name, weight, style: "normal", data: readFileSync(file) }));

const drawers = {
  async satori() {
    const { default: satori } = await import("satori");
    const { Resvg } = await import("@resvg/resvg-js");
    const options = { width: W, height: H, fonts: fonts() };
    return {
      async pixels(tree) {
        const svg = await satori(element(tree), options);
        const picture = new Resvg(svg, { font: { loadSystemFonts: false } }).render();
        return { pixels: picture.pixels, size: [picture.width, picture.height] };
      },
      formats: { svg: (tree) => satori(element(tree), options) },
    };
  },
  async takumi() {
    const { Renderer } = await import("@takumi-rs/core");
    const { fromJsx } = await import("@takumi-rs/helpers/jsx");
    const renderer = new Renderer();
    for (const font of fonts()) await renderer.registerFont(font);
    const size = { width: W, height: H };
    const as = (format) => async (tree) => {
      const { node, css } = await fromJsx(element(tree));
      return renderer.render(node, { ...size, format, ...(css && { css }) });
    };
    const moving = (format) => async (tree) => {
      const { node } = await fromJsx(element(tree));
      return renderer.renderAnimation({ ...size, format, fps: 10, scenes: [{ node, durationMs: 300 }] });
    };
    return {
      pixels: async (tree) => ({ pixels: await as("raw")(tree), size: [W, H] }),
      formats: {
        ...Object.fromEntries(["png", "jpeg", "webp", "avif", "ico"].map((f) => [f, as(f)])),
        svg: async (tree) => renderer.renderSvg((await fromJsx(element(tree))).node, size),
        ...Object.fromEntries(["apng", "gif", "webp"].map((f) => [`moving-${f}`, moving(f)])),
      },
    };
  },
};

// Runs in a process of its own: `compare.mjs --draw <engine>`.
async function draw(engine) {
  const { pixels: render, formats } = await drawers[engine]();
  for (const [id, tree] of jobs(engine)) {
    const path = `${OUT}${engine}/${id}`;
    try {
      const { pixels, size } = await render(tree);
      if (pixels.length !== W * H * 4) throw new Error(`drew ${size.join(" x ")} pixels, not ${W} x ${H}`);
      writeFileSync(`${path}.rgba`, pixels);
    } catch (e) {
      writeFileSync(`${path}.txt`, String(e.message));
    }
  }
  for (const [name, make] of Object.entries(formats)) {
    try {
      writeFileSync(`${OUT}${engine}/format-${name}`, await make(cases[0].tree));
    } catch {
      // Not one it writes: a file that is not there.
    }
  }
}

const run = (command, args) => new Promise((done, fail) => {
  let said = "";
  const child = spawn(command, args, { stdio: ["ignore", "ignore", "pipe"] });
  child.stderr.on("data", (d) => (said += d));
  child.on("error", fail);
  child.on("close", (code) => (code === 0 ? done() : fail(new Error(`${command} ${args.slice(0, 2).join(" ")}: ${said.slice(-2000)}`))));
});

function treeframe() {
  for (const [id, tree] of jobs("treeframe")) writeFileSync(`${OUT}treeframe/${id}.json`, JSON.stringify(tree));
  const images = Object.entries(IMAGES).map(([k, f]) => `${k}=${f}`);
  return run(at("../../target/release/examples/compare"), [`${OUT}treeframe`, W, H, ...images, ...FONTS.map((f) => f[2])].map(String));
}

const UNITLESS = new Set(["fontWeight", "lineHeight", "opacity", "flexGrow", "flexShrink", "flex", "zIndex", "order", "scale", "WebkitLineClamp", "columnCount"]);
const escape = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const kebab = (s) => (s.startsWith("--") ? s : s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`));

function html(node, svg = false) {
  if (node.type === "#text") return escape(node.text);
  if (node.type === "style") return `<style>${node.children[0].text}</style>`;
  svg ||= node.type === "svg";
  let out = `<${node.type}`;
  for (const [key, value] of Object.entries(node)) {
    if (["type", "children", "style", "src"].includes(key)) continue;
    const name = key === "className" ? "class" : svg && key !== "viewBox" ? kebab(key) : key;
    out += ` ${name}="${escape(value)}"`;
  }
  if (node.src) out += ` src="${DATA[node.src]}"`;
  if (node.style) {
    const css = Object.entries(node.style).map(([k, v]) => `${kebab(k)}: ${typeof v === "number" && !UNITLESS.has(k) ? `${v}px` : urls(v)}`);
    out += ` style="${escape(css.join("; "))}"`;
  }
  if (node.type === "img") return `${out}>`;
  return `${out}>${(node.children ?? []).map((c) => html(c, svg)).join("")}</${node.type}>`;
}

const browser = () => process.env.CHROME ?? ["google-chrome", "chromium", "chromium-browser"].find((c) => spawnSync(c, ["--version"]).status === 0);

// One page with a cell per picture, each a shadow root, so that a case's
// stylesheet and ids are its own.
async function chrome() {
  const command = browser();
  if (!command) throw new Error("no Chrome or Chromium (or set CHROME)");
  const all = jobs("chrome");
  const across = 20;
  const down = Math.ceil(all.length / across);
  const faces = FONTS.map(([name, weight, file]) => `@font-face { font-family: "${name}"; font-weight: ${weight}; src: url(${pathToFileURL(file)}); }`);
  const families = [...new Set(FONTS.map((f) => `"${f[0]}"`))].join(", ");
  const cells = all.map(([, tree], i) => `<div class="c" style="left: ${(i % across) * W}px; top: ${Math.floor(i / across) * H}px"><template shadowrootmode="open">${html(tree)}</template></div>`);
  writeFileSync(`${OUT}page.html`, `<!doctype html><meta charset="utf-8"><style>${faces.join("\n")}
body { margin: 0; background: #fff; font-family: ${families}; }
.c { position: absolute; width: ${W}px; height: ${H}px; overflow: hidden; contain: strict; }</style>${cells.join("\n")}`);
  const profile = mkdtempSync(join(tmpdir(), "treeframe-compare-"));
  try {
    await run(command, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--font-render-hinting=none", "--disable-lcd-text", "--force-device-scale-factor=1", "--allow-file-access-from-files",
      `--user-data-dir=${profile}`, `--window-size=${across * W},${down * H}`, "--virtual-time-budget=10000", `--screenshot=${OUT}chrome.png`, pathToFileURL(`${OUT}page.html`).href]);
  } finally {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
  const sheet = readPng(readFileSync(`${OUT}chrome.png`));
  if (sheet.width !== across * W || sheet.height !== down * H) throw new Error(`Chrome drew ${sheet.width} x ${sheet.height}`);
  all.forEach(([id], i) => {
    const out = Buffer.alloc(W * H * 4);
    for (let y = 0; y < H; y += 1) {
      const from = ((Math.floor(i / across) * H + y) * sheet.width + (i % across) * W) * 4;
      sheet.pixels.copy(out, y * W * 4, from, from + W * 4);
    }
    writeFileSync(`${OUT}chrome/${id}.rgba`, out);
  });
}

// ------------------------------------------------------------------- pictures

// Chrome's screenshot: eight bits, RGB or RGBA, not interlaced.
function readPng(file) {
  const [width, height, type] = [file.readUInt32BE(16), file.readUInt32BE(20), file[25]];
  if (file[24] !== 8 || ![2, 6].includes(type) || file[28]) throw new Error("a kind of PNG this does not read");
  const data = [];
  for (let i = 8; i < file.length; i += 12 + file.readUInt32BE(i)) {
    if (file.toString("latin1", i + 4, i + 8) === "IDAT") data.push(file.subarray(i + 8, i + 8 + file.readUInt32BE(i)));
  }
  const raw = inflateSync(Buffer.concat(data));
  const n = type === 6 ? 4 : 3;
  const stride = width * n;
  const pixels = Buffer.alloc(width * height * 4, 255);
  let above = Buffer.alloc(stride);
  for (let y = 0; y < height; y += 1) {
    const filter = raw[y * (stride + 1)];
    const row = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x += 1) {
      const a = x < n ? 0 : row[x - n];
      const b = above[x];
      const c = x < n ? 0 : above[x - n];
      const p = a + b - c;
      const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
      row[x] += [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
    }
    for (let x = 0; x < width; x += 1) for (let k = 0; k < n; k += 1) pixels[(y * width + x) * 4 + k] = row[x * n + k];
    above = row;
  }
  return { width, height, pixels };
}

const CRC = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function png(rgb) {
  const chunk = (name, data) => {
    const body = Buffer.concat([Buffer.from(name, "latin1"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length);
    body.copy(out, 4);
    let crc = 0xffffffff;
    for (const byte of body) crc = CRC[(crc ^ byte) & 255] ^ (crc >>> 8);
    out.writeUInt32BE((crc ^ 0xffffffff) >>> 0, body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(W);
  head.writeUInt32BE(H, 4);
  head.set([8, 2], 8);
  const rows = Buffer.alloc((W * 3 + 1) * H);
  for (let y = 0; y < H; y += 1) Buffer.from(rgb.buffer, y * W * 3, W * 3).copy(rows, y * (W * 3 + 1) + 1);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

// A picture on white, as RGB, or the error that came instead.
function picture(engine, id) {
  const path = `${OUT}${engine}/${id}`;
  if (existsSync(`${path}.txt`)) return { error: readFileSync(`${path}.txt`, "utf8") };
  const from = readFileSync(`${path}.rgba`);
  const rgb = new Uint8Array(W * H * 3);
  for (let i = 0; i < W * H; i += 1) {
    const alpha = from[i * 4 + 3];
    for (let k = 0; k < 3; k += 1) rgb[i * 3 + k] = Math.round((from[i * 4 + k] * alpha + 255 * (255 - alpha)) / 255);
  }
  writeFileSync(`${path}.png`, png(rgb));
  return { rgb };
}

// The percentage of `a`'s pixels that nothing beside them in `b` is near to.
function strays(a, b) {
  let count = 0;
  for (let y = 0; y < H; y += 1) {
    for (let x = 0; x < W; x += 1) {
      for (let k = 0; k < 3; k += 1) {
        let [low, high] = [255, 0];
        for (let v = Math.max(0, y - 1); v <= Math.min(H - 1, y + 1); v += 1) {
          for (let u = Math.max(0, x - 1); u <= Math.min(W - 1, x + 1); u += 1) {
            const c = b[(v * W + u) * 3 + k];
            if (c < low) low = c;
            if (c > high) high = c;
          }
        }
        const c = a[(y * W + x) * 3 + k];
        if (c > high + NEAR || c < low - NEAR) {
          count += 1;
          break;
        }
      }
    }
  }
  return (count / (W * H)) * 100;
}
const difference = (a, b) => Math.max(strays(a, b), strays(b, a));

// What a file is, by its first bytes: a library may take a format's name and
// write another.
const FORMATS = {
  PNG: ["png", (f) => f.latin1Slice(1, 4) === "PNG" && !f.includes("acTL")],
  JPEG: ["jpeg", (f) => f[0] === 0xff && f[1] === 0xd8],
  WebP: ["webp", (f) => f.latin1Slice(8, 12) === "WEBP" && !f.includes("ANIM")],
  AVIF: ["avif", (f) => f.latin1Slice(4, 12) === "ftypavif"],
  ICO: ["ico", (f) => f.readUInt32LE(0) === 0x10000],
  SVG: ["svg", (f) => f.includes("<svg")],
  "Animated PNG": ["moving-apng", (f) => f.latin1Slice(1, 4) === "PNG" && f.includes("acTL")],
  "Animated GIF": ["moving-gif", (f) => f.latin1Slice(0, 3) === "GIF"],
  "Animated WebP": ["moving-webp", (f) => f.latin1Slice(8, 12) === "WEBP" && f.includes("ANIM")],
};
const writes = (engine, [name, is]) => existsSync(`${OUT}${engine}/format-${name}`) && is(readFileSync(`${OUT}${engine}/format-${name}`));

function judge(engine, c, wanted, plain, id = c.id) {
  const got = picture(engine, id);
  if (got.error) return { verdict: "error", message: got.error.split("\n")[0].replaceAll(/data:[^)"]{40,}/g, "data:…").slice(0, 300) };
  const off = Number(Math.min(...wanted.map((w) => difference(got.rgb, w))).toFixed(2));
  if (off <= MATCH) return { verdict: "match", off };
  const without = picture(engine, `${c.id}-`);
  const ignored = without.rgb && Buffer.compare(without.rgb, got.rgb) === 0 && Buffer.compare(wanted[0], plain) !== 0;
  return { verdict: ignored ? "ignored" : "differs", off };
}

// --------------------------------------------------------------------- report

const WORDS = { match: "✅ right", differs: "⚠️ differs", ignored: "❌ ignored", error: "❌ refused" };
const title = (name) => ({ treeframe: "TreeFrame", takumi: "Takumi", satori: "Satori" })[name];

const refusal = (r, e) => r[e].verdict === "error";
const right = (r, e) => r[e].verdict === "match";
const percent = (n, of) => `${Math.round((n / of) * 100)}%`;
const table = (first, rest, rows) => [`| ${first} | ${rest.join(" | ")} |`, `| --- |${" ---: |".repeat(rest.length)}`, ...rows.map((r) => `| ${r.join(" | ")} |`)];
const mark = (r, e) => WORDS[r[e].verdict] + (r[e].verdict === "differs" ? ` (${r[e].off}%)` : "");
// A tick for all of them, a cross for less than half.
const share = (n, of) => `${n === of ? "✅" : n * 2 < of ? "❌" : "⚠️"} ${n} of ${of}`;
const each = (make) => ENGINES.map(make);

// What real templates use (`tsr usage`). A feature counts in the scores when
// at least one template in a hundred has it, whoever draws it right.
const USAGE = JSON.parse(readFileSync(at("../usage/counts.json"), "utf8"));
const COMMON = 0.01;
const WRITTEN = "Ways to write styles";
// The features of the batches begun so far (docs/PLAN.md, D22) count as well,
// however rare. Their variants, such as a grid of lines, do not count again.
const PLANNED = new Set([
  "background-image: url()", "background-size, position, repeat", "background-size: cover", "background-repeat: space, round",
  "several backgrounds", "background-clip / origin", "background-clip: text", "-webkit-text-fill-color",
  "linear-gradient in oklch", "conic-gradient", "repeating-linear-gradient", "repeating-radial-gradient", "repeating-conic-gradient",
  "calc()", "min() / max() / clamp()", "var()", "color-mix()",
]);
const using = (r) => {
  const i = USAGE.labels.indexOf(r.label);
  return i < 0 ? 0 : USAGE.templates.filter((t) => t.includes(i)).length;
};
// How styles are written is a choice of each library, not something it draws.
const writing = (rows) => rows.filter((r) => r.group === WRITTEN);
const common = (rows) => rows.filter((r) => r.group !== WRITTEN && (PLANNED.has(r.label) || using(r) >= COMMON * USAGE.templates.length)).sort((a, b) => using(b) - using(a));
const used = (r) => percent(using(r), USAGE.templates.length);
const kinds = () => Object.entries(USAGE.kinds).map(([kind, n]) => `${n} ${KINDS[kind].title.toLowerCase()}`).join(", ");

// The templates whose every feature the library draws right, however their
// styles are written.
function whole(rows, e) {
  const of = USAGE.labels.map((label) => rows.find((r) => r.label === label));
  const fails = new Set(of.flatMap((r, i) => (r && r.group !== WRITTEN && !right(r, e) ? [i] : [])));
  return USAGE.templates.filter((t) => !t.some((i) => fails.has(i))).length;
}

function scores({ rows: all, formats, mistakes: slips }) {
  const rows = common(all);
  const groups = [...new Set(all.map((r) => r.group))].filter((g) => rows.some((r) => r.group === g));
  const wrong = (e) => rows.filter((r) => ["differs", "ignored"].includes(r[e].verdict)).length;
  const sum = (list) => list.reduce((n, r) => n + using(r), 0);
  return [
    ...table("", each(title), [
      ["**Features drawn right**", ...each((e) => `**${rows.filter((r) => right(r, e)).length} of ${rows.length}**`)],
      ["The same, by how many templates use each", ...each((e) => percent(sum(rows.filter((r) => right(r, e))), sum(rows)))],
      ["Templates with nothing it draws wrong or refuses", ...each((e) => percent(whole(all, e), USAGE.templates.length))],
      ["Drawn wrong or left out, with no error", ...each((e) => `${wrong(e) === 0 ? "✅" : "❌"} ${wrong(e)}`)],
      ["Refused with an error", ...each((e) => String(rows.filter((r) => refusal(r, e)).length))],
      ["Mistakes in a tree it reports", ...each((e) => share(slips.filter((m) => m[e]).length, slips.length))],
      ["File formats it writes", ...each((e) => `${formats.filter((m) => m[e]).length} of ${formats.length}`)],
    ]),
    "", "Right, by group (✅ all, ⚠️ half or more, ❌ fewer):", "",
    ...table("", each(title), groups.map((g) => {
      const list = rows.filter((r) => r.group === g);
      return [g, ...each((e) => share(list.filter((r) => right(r, e)).length, list.length))];
    })),
  ];
}

const others = ENGINES.filter((e) => e !== "treeframe");
const ahead = (rows) => common(rows).filter((r) => right(r, "treeframe") && others.some((e) => !right(r, e)));
const behind = (rows) => common(rows).filter((r) => !right(r, "treeframe") && others.some((e) => right(r, e)));
const feature = (rows) => table("Feature", ["Templates that use it", ...each(title)], rows.map((r) => [r.label, used(r), ...each((e) => mark(r, e))]));
const CHOICE = () => `The features are those that at least ${COMMON * 100}% of ${USAGE.templates.length} public templates use (${kinds()}), counted by a script, and those of the batches in docs/PLAN.md begun so far, however rare. Whether a template has nothing drawn wrong goes by these features one at a time, not by drawing the template. How its styles are written does not count.`;
const RULE = `A picture is right when at most ${MATCH}% of its pixels are not as in the picture the CSS specifications ask for. Chrome draws that picture; where Chrome breaks a rule, the specification wins.`;
const madeBy = ({ versions, date }) => `Drawn ${date} with TreeFrame ${versions.treeframe}, Takumi ${versions.takumi}, Satori ${versions.satori} (its SVG drawn by resvg-js ${versions.resvg}) and ${versions.chrome}. Templates counted ${USAGE.date}.`;

const ways = (rows) => [
  ...table("Styles written as", ["Templates that do", ...each(title)], writing(rows).map((r) => [r.label, used(r), ...each((e) => (right(r, e) ? "✅" : "–"))])), "",
  "This is a choice, not a score. TreeFrame takes `style` objects and Tailwind classes: Tailwind's breakpoints do what `@media` does with a width, and an element of its own what `::before` does.",
];

// The README's part: the scores, and where TreeFrame is ahead and behind.
function summary(results) {
  const { rows } = results;
  return [
    ...scores(results), "", CHOICE(), "",
    "**Where TreeFrame is ahead:**", "", ...feature(ahead(rows)), "",
    "**Where TreeFrame falls short:**", "", ...feature(behind(rows)), "",
    "**How styles are written:**", "", ...ways(rows), "",
    RULE, "", madeBy(results),
  ].join("\n");
}

function report(results) {
  const { rows, formats, mistakes: slips } = results;
  const counted = common(rows);
  const rare = rows.filter((r) => !counted.includes(r) && r.group !== WRITTEN);
  const refused = rows.filter((r) => refusal(r, "treeframe"));
  const yes = (first, list, words) => table(first, each(title), list.map((r) => [r.label, ...each((e) => words[r[e]])]));
  const rules = rows.filter((r) => r.spec);
  const groups = (list) => [...new Set(rows.map((r) => r.group))].filter((g) => list.some((r) => r.group === g)).flatMap((g) => [`### ${g}`, "", ...feature(list.filter((r) => r.group === g)), ""]);
  const lines = [
    "# TreeFrame, Takumi and Satori, feature by feature", "",
    "<!-- Written by `tsr compare` from results.json and ../usage/counts.json. Do not edit. -->", "",
    `${rows.length} features, each a small tree drawn by every library; ${counted.length} make the scores. ${RULE}`, "",
    CHOICE(), "", madeBy(results), "",
    "To reproduce it, run `tsr compare`: it needs Node and Chrome or Chromium. The pictures are then in `target/compare/index.html`, side by side. [cases.mjs](cases.mjs) has the trees. `tsr usage` counts the templates again: [sources.json](../usage/sources.json) lists them, one from each repository, and [detectors.mjs](../usage/detectors.mjs) says how each feature is found in one.", "",
    "| | What it means |", "| --- | --- |",
    `| ${WORDS.match} | As the specifications say |`,
    `| ${WORDS.differs} | Drawn, but otherwise; the number is the percentage of pixels that are not right |`,
    `| ${WORDS.ignored} | The picture is the same with and without the feature, and no error was given; the library may have printed a warning |`,
    `| ${WORDS.error} | An error, and no picture |`, "",
    "A library may have chosen another default, which counts as a difference here. Each case tries a feature in one way only.", "",
    "## Scores", "", ...scores(results), "",
    `${refused.filter((r) => r.treeframe.message.includes("Hint: ")).length} of TreeFrame's ${refused.length} refusals, common or rare, say what to write instead.`, "",
    "## Where TreeFrame is ahead", "", "Features it draws right and another library does not.", "", ...feature(ahead(rows)), "",
    "## Where TreeFrame falls short", "", "Features another library draws right and it does not.", "", ...feature(behind(rows)), "",
    "## How styles are written", "", ...ways(rows), "",
    "## Where Chrome is not as the specification says", "", "Not in the scores.", "",
    ...table("Feature", ["Chrome", ...each(title), "The rule"], rules.map((r) => [r.label, mark(r.spec, "chrome"), ...each((e) => mark(r, e)), `${r.spec.rule} ([${r.spec.in}](${r.spec.link}))`])), "",
    "## Files", "", "What each library writes by itself, by the first bytes of the file.", "", ...yes("Format", formats, { true: "✅ yes", false: "❌ no" }), "",
    "## Mistakes", "", "Whether a mistake in a tree is an error, or a picture comes out all the same.", "", ...yes("Mistake", slips, { true: "✅ an error", false: "❌ a picture" }), "",
    "## Features that templates use", "", ...groups(counted),
    "## Rare features", "", `Used by fewer than ${COMMON * 100}% of the templates, or not looked for in them, and in no batch begun so far. Not in the scores.`, "", ...groups(rare),
  ];
  return `${lines.join("\n").trimEnd()}\n`;
}

function gallery(rows) {
  const cell = (r, e) => (r[e]?.verdict === "error" ? `<td class="e">${escape(r[e].message)}</td>` : `<td><img src="${e}/${r.id}.png"><br>${e === "chrome" ? "" : `${WORDS[r[e].verdict]} ${r[e].off}%`}</td>`);
  const all = ["chrome", ...ENGINES];
  return `<!doctype html><meta charset="utf-8"><title>tsr compare</title><style>body { font: 14px sans-serif; } td { vertical-align: top; width: ${W}px; } img { border: 1px solid #ccc; } .e { color: #b00; }</style><table><tr><th>${["Feature", ...all].join("<th>")}</tr>${rows.map((r) => `<tr><th>${r.id} ${escape(r.label)}</th>${all.map((e) => cell(r, e)).join("")}</tr>`).join("\n")}</table>`;
}

async function measure() {
  rmSync(OUT, { recursive: true, force: true });
  for (const d of ["chrome", ...ENGINES]) mkdirSync(OUT + d, { recursive: true });
  await Promise.all([treeframe(), chrome(), ...Object.keys(drawers).map((e) => run(process.execPath, [fileURLToPath(import.meta.url), "--draw", e]))]);
  const vacuous = [];
  const kept = [];
  const rows = cases.map((c) => {
    const wanted = [c.id, ...c.also.map((_, i) => `${c.id}+${i}`)].map((id) => picture("chrome", id).rgb);
    const plain = picture("chrome", `${c.id}-`).rgb;
    // A feature Chrome does not show would match whatever a library does.
    if (JSON.stringify(c.spelled.chrome ?? c.tree) !== JSON.stringify(c.without) && Buffer.compare(wanted[0], plain) === 0) vacuous.push(c.label);
    const spec = c.spec && { rule: c.spec.rule, in: c.spec.in, link: c.spec.link, chrome: judge("chrome", c, wanted, plain, `${c.id}!`) };
    if (spec?.chrome.verdict === "match") kept.push(c.label);
    return { id: c.id, group: c.group, label: c.label, spec, ...Object.fromEntries(ENGINES.map((e) => [e, judge(e, c, wanted, plain)])) };
  });
  if (vacuous.length) throw new Error(`Chrome draws these the same without the feature: ${vacuous.join(", ")}`);
  if (kept.length) throw new Error(`Chrome keeps these rules now: ${kept.join(", ")}`);
  const pins = JSON.parse(readFileSync(at("../package.json"), "utf8")).dependencies;
  const versions = {
    treeframe: /^version = "(.*)"/m.exec(readFileSync(at("../../Cargo.toml"), "utf8"))[1],
    takumi: pins["@takumi-rs/core"],
    satori: pins.satori,
    resvg: pins["@resvg/resvg-js"],
    chrome: spawnSync(browser(), ["--version"], { encoding: "utf8" }).stdout.trim(),
  };
  const rest = {
    formats: Object.entries(FORMATS).map(([label, f]) => ({ label, ...Object.fromEntries(ENGINES.map((e) => [e, writes(e, f)])) })),
    mistakes: mistakes.map(([label], i) => ({ label, ...Object.fromEntries(ENGINES.map((e) => [e, existsSync(`${OUT}${e}/mistake-${i}.txt`)])) })),
  };
  writeFileSync(RESULTS, `${JSON.stringify({ versions, date: new Date().toISOString().slice(0, 10), rows, ...rest }, null, 1)}\n`);
  writeFileSync(`${OUT}index.html`, gallery(rows));
}

const mode = process.argv[2];
if (mode === "--draw") {
  await draw(process.argv[3]);
} else {
  if (!mode) await measure();
  const unknown = JSON.parse(readFileSync(RESULTS, "utf8")).rows.filter((r) => !(r.label in detectors));
  if (unknown.length || USAGE.labels.some((l) => !cases.some((c) => c.label === l))) throw new Error("bench/usage/ does not have these cases: see detectors.mjs, then run `tsr usage`");
  const results = JSON.parse(readFileSync(RESULTS, "utf8"));
  const text = report(results);
  const before = readFileSync(README, "utf8");
  const marks = /(<!-- compare:start[^>]*-->\n)[\s\S]*?(\n<!-- compare:end -->)/;
  if (!marks.test(before)) throw new Error("README.md has no compare markers");
  const after = before.replace(marks, (_, a, b) => a + summary(results) + b);
  if (mode === "--check") {
    if (!existsSync(REPORT) || readFileSync(REPORT, "utf8") !== text || after !== before) {
      console.error("bench/compare/COMPARISON.md or README.md's table is not what results.json gives: run `node bench/compare/compare.mjs --write`");
      process.exit(1);
    }
    console.log("✓ bench/compare/COMPARISON.md and README.md's table");
  } else {
    writeFileSync(REPORT, text);
    writeFileSync(README, after);
    console.log(text.slice(text.indexOf("## Scores"), text.indexOf("## Files")));
  }
}
