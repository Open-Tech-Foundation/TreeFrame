// Where Chrome puts text, for crates/otf-treeframe/tests/text.rs: the cases
// below, each a tree as TreeFrame reads it, in the tests' font. No case has letters that the font joins.
//
//   node scripts/chrome/text.mjs <out.json>
//
// For each case it writes the size of the box, and for every character that
// is not a space where its box starts and how high it is: [x, top, height].
//
// Text renders as by default: under `text-rendering: geometricPrecision`,
// Chrome on Linux moves a pixel from some fonts' ascent to their descent,
// which it does nowhere else.
//
// Needs Chrome or Chromium (CHROME says where).
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const font = readFileSync(resolve(here, "../../crates/otf-treeframe/tests/fonts/Cantarell-VF.otf"));

const span = (style, ...children) => ({ type: "span", style, children });
const atom = (width, height, style = {}) => span({ display: "inline-block", width, height, ...style });
const dir = (dir, style, ...children) => ({ ...span(style, ...children), dir });
const LONG = "incomprehensibilities";
const CASES = [
  // A `white-space` of its own.
  ["nowrap in a paragraph", { width: 120 }, "one two ", span({ whiteSpace: "nowrap" }, "three four nine"), " six seven"],
  ["wrapping in nowrap", { width: 120, whiteSpace: "nowrap" }, "one two three ", span({ whiteSpace: "normal" }, "four nine six"), " seven"],
  ["nowrap spans side by side", { width: 90 }, span({ whiteSpace: "nowrap" }, "one two"), span({ whiteSpace: "nowrap" }, " three four"), " nine"],
  ["nowrap around objects", { width: 100 }, "ab ", span({ whiteSpace: "nowrap" }, atom(40, 10), atom(40, 10), "cd"), " ef"],
  ["pre in a paragraph", { width: 140 }, "one ", span({ whiteSpace: "pre" }, "a   b\nc"), " two three four"],
  ["pre-wrap in a paragraph", { width: 90 }, "one ", span({ whiteSpace: "pre-wrap" }, "a    b     c   d"), " two"],
  ["pre-line in a paragraph", { width: 140 }, "one ", span({ whiteSpace: "pre-line" }, "a   b\nc  d"), " two"],
  // Spaces at the end of a line.
  ["pre-wrap hangs", { width: 60, whiteSpace: "pre-wrap" }, "abcd        efgh"],
  ["break-spaces wraps", { width: 60, whiteSpace: "break-spaces" }, "abcd             efgh"],
  ["break-spaces centred", { width: 100, whiteSpace: "break-spaces", textAlign: "center" }, "ab   \ncd"],
  ["pre centred", { width: 100, whiteSpace: "pre", textAlign: "center" }, "ab   \ncd"],
  ["width of pre", { display: "inline-block", whiteSpace: "pre" }, "ab   "],
  ["width of pre-wrap", { display: "inline-block", whiteSpace: "pre-wrap" }, "ab   "],
  // `word-break` and `overflow-wrap` of its own.
  ["break-all in a paragraph", { width: 100 }, "one two ", span({ wordBreak: "break-all" }, LONG), " three"],
  ["normal in break-all", { width: 100, wordBreak: "break-all" }, "one two th ", span({ wordBreak: "normal" }, "extraordinary"), " fourteen"],
  ["break-word in a paragraph", { width: 90 }, "one ", span({ overflowWrap: "break-word" }, LONG), " two"],
  ["break-word beside a long word", { width: 90 }, LONG, " ", span({ overflowWrap: "break-word" }, LONG)],
  ["break-word and least width", { width: 60 }, span({ display: "inline-block", overflowWrap: "break-word" }, LONG)],
  // Spacing.
  ["word spacing", { width: 160, wordSpacing: 10 }, "one two three four nine"],
  ["word spacing of its own", { width: 200 }, "one two ", span({ wordSpacing: "1em", fontSize: 12 }, "three four nine"), " six seven"],
  ["negative word spacing", { width: 160, wordSpacing: -2 }, "one two three four nine"],
  ["both spacings", { width: 200, wordSpacing: 6, letterSpacing: 1 }, "one two three four nine"],
  // Boxes with nothing in them.
  ["padded empty", { width: 200 }, "one", span({ paddingLeft: 20 }), "two"],
  ["padded empty at a line's end", { width: 60 }, "one two", span({ paddingLeft: 20 }), " three"],
  ["empty in a box", { width: 200 }, "one", span({ paddingRight: 5 }, "two", span({ paddingLeft: 20 })), "three"],
  ["empty in an empty box", { width: 200 }, "one", span({ paddingRight: 5 }, span({ paddingLeft: 20 })), "three"],
  ["only an empty box", { width: 200 }, span({ paddingLeft: 20 })],
  ["only a bordered empty box", { width: 200 }, span({ borderTop: "3px solid red" })],
  ["only a padded top", { width: 200 }, span({ paddingTop: 4 })],
  ["only a margin", { width: 200 }, span({ marginLeft: 4 })],
  ["only margins that cancel", { width: 200 }, span({ marginLeft: 4, marginRight: -4 })],
  ["only spaces kept", { width: 200, whiteSpace: "pre" }, "   "],
  ["only spaces kept in a span", { width: 200 }, span({ whiteSpace: "break-spaces" }, "  ")],
  ["empty with no edges", { width: 200 }, span({ backgroundColor: "red" })],
  ["negative margins", { width: 200 }, "one", atom(30, 10, { marginLeft: -40 }), "two"],
  // An element with a `dir` of its own: its edges, and the spaces around it.
  ...["ltr", "rtl"].flatMap((own) => [
    [`edges of an ${own} span`, { width: 300 }, "one ", dir(own, { paddingLeft: 20, paddingRight: 5 }, "two three"), " nine"],
    [`edges of a wrapped ${own} span`, { width: 90 }, "one ", dir(own, { paddingLeft: 20, marginRight: 6 }, "two three four nine"), " six"],
    [`edges of an ${own} span in one of the other`, { width: 300 }, dir(own === "ltr" ? "rtl" : "ltr", { borderLeft: "7px solid red" }, "one ", dir(own, { paddingLeft: 20 }, "two"), " six"), " nine"],
    [`a space before an ${own} span's end`, { width: 100, textAlign: "right" }, "one ", dir(own, {}, "two ")],
    [`an empty ${own} span`, { width: 200 }, "one", dir(own, { paddingLeft: 20, marginRight: 6 }), "two"],
  ]),
  // The last line, and those before a break.
  ...["auto", "justify", "end", "center"].flatMap((textAlignLast) => [
    [`justified, last ${textAlignLast}`, { width: 130, textAlign: "justify", textAlignLast }, "one two three four nine six", { type: "br" }, "seven nine"],
    [`right, last ${textAlignLast}`, { width: 130, textAlign: "right", textAlignLast }, "one two three four nine six", { type: "br" }, "seven nine"],
  ]),
  ["one word, last justified", { width: 130, textAlignLast: "justify" }, "one"],
  // How high lines are, and where text is in them.
  ...[11, 12.5, 14, 16, 17, 19, 24, 33].flatMap((fontSize) => [
    [`${fontSize} px normal`, { width: 200, fontSize }, "one"],
    [`${fontSize} px at 1.5`, { width: 200, fontSize, lineHeight: 1.5 }, "one", { type: "br" }, "two"],
    [`${fontSize} px at 1.2`, { width: 200, fontSize, lineHeight: 1.2 }, "one"],
    [`${fontSize} px at 1`, { width: 200, fontSize, lineHeight: 1 }, "one"],
    [`${fontSize} px at 25 px`, { width: 200, fontSize, lineHeight: "25px" }, "one"],
  ]),
  ["sizes on a line", { width: 300, lineHeight: 1.5 }, "one ", span({ fontSize: 26 }, "two"), " three"],
  ["sizes on a normal line", { width: 300 }, "one ", span({ fontSize: 26 }, "two"), " three"],
  ["line heights on a line", { width: 300, lineHeight: 1.25 }, "one ", span({ lineHeight: "41px" }, "two"), " three"],
  ["raised and lowered", { width: 300, lineHeight: 1.4 }, "one", span({ verticalAlign: "super", fontSize: 11 }, "two"), span({ verticalAlign: "sub", fontSize: 11 }, "three")],
  ["only an object", { width: 300 }, atom(20, 10)],
  ["only text in an object", { width: 300 }, span({ display: "inline-block" }, "one")],
  ["text in the middle", { width: 300, lineHeight: 1.5 }, "one ", span({ verticalAlign: "middle" }, "two"), span({ verticalAlign: "middle", fontSize: 25 }, "three")],
  ["an object beside text", { width: 300, lineHeight: 1.4 }, "one ", atom(20, 31), " two"],
  ["an object in the middle", { width: 300 }, "one ", atom(20, 31, { verticalAlign: "middle" }), " two"],
  ["objects at text-top and text-bottom", { width: 300, lineHeight: 1.7 }, "one ", atom(20, 9, { verticalAlign: "text-top" }), atom(20, 9, { verticalAlign: "text-bottom" })],
];

const [out] = process.argv.slice(2);
const node = (n) => (typeof n === "string" ? { type: "#text", text: n } : { ...n, ...(n.children && { children: n.children.map(node) }) });
const cases = CASES.map(([name, style, ...children]) => ({ name, tree: node({ type: "div", style, children }) }));

const UNITLESS = new Set(["lineHeight"]);
const kebab = (s) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
const css = (style) =>
  Object.entries(style)
    .map(([k, v]) => `${kebab(k)}: ${typeof v === "number" && !UNITLESS.has(k) ? `${v}px` : v}`)
    .join("; ");
const html = (n) =>
  n.type === "#text" ? n.text
    : n.type === "br" ? "<br>"
      : `<${n.type}${n.dir ? ` dir="${n.dir}"` : ""} style="${css(n.style)}">${n.children.map(html).join("")}</${n.type}>`;

const measure = () => {
  const round = (n) => Math.round(n * 1000) / 1000;
  const found = [...document.querySelectorAll("body > section > div")].map((div) => {
    const at = div.getBoundingClientRect();
    const chars = [];
    const texts = document.createTreeWalker(div, NodeFilter.SHOW_TEXT);
    for (let t = texts.nextNode(); t; t = texts.nextNode())
      for (let i = 0; i < t.data.length; i++) {
        if (/\s/.test(t.data[i])) continue;
        const range = document.createRange();
        range.setStart(t, i);
        range.setEnd(t, i + 1);
        const r = range.getBoundingClientRect();
        chars.push([r.x - at.x, r.y - at.y, r.height].map(round));
      }
    return { size: [at.width, at.height].map(round), chars };
  });
  document.body.innerHTML = `<pre>FOUND${JSON.stringify(found)}FOUND</pre>`;
};

const temp = mkdtempSync(join(tmpdir(), "otf-chrome-"));
try {
  const page = join(temp, "text.html");
  writeFileSync(page, `<!doctype html><meta charset="utf-8"><style>
@font-face { font-family: Cantarell; font-weight: 100 900; src: url(data:font/otf;base64,${font.toString("base64")}); }
html { font: 16px Cantarell; }
section { width: 400px; display: flow-root; }
</style><body>${cases.map((c) => `<section>${html(c.tree)}</section>`).join("")}
<script>addEventListener("load", async () => { await document.fonts.load("16px Cantarell"); await document.fonts.ready; (${measure})(); });</script>`);
  const chrome = process.env.CHROME || "google-chrome";
  const dom = execFileSync(chrome, [
    "--headless=new", "--disable-gpu", "--no-sandbox", "--force-device-scale-factor=1",
    `--user-data-dir=${join(temp, "profile")}`, "--virtual-time-budget=10000", "--dump-dom", `file://${page}`,
  ], { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] });
  const found = JSON.parse(dom.split("FOUND")[1]);
  if (found.length !== cases.length) throw new Error("Chrome measured another number of cases");
  const lines = cases.map((c, i) => JSON.stringify({ ...c, ...found[i] }));
  writeFileSync(out, `[\n${lines.join(",\n")}\n]\n`);
} finally {
  rmSync(temp, { recursive: true, force: true });
}
