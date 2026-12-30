// `tsr bench:stages`: where the time of TreeFrame's social card goes, stage by
// stage, at the default PNG level (7), the fastest that compresses (1) and
// stored (0). Prints a table and writes bench/stages.json.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { busy, median } from "./machine.mjs";
import { templates, toTreeFrame } from "./templates.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const ROUNDS = 3;
const SECONDS = "6";

mkdirSync(at("../target/bench/"), { recursive: true });
const json = at("../target/bench/card.json");
writeFileSync(json, JSON.stringify(toTreeFrame(templates.card.tree)));
const fonts = [400, 700].map((w) => at(`./node_modules/@fontsource/noto-sans/files/noto-sans-latin-${w}-normal.woff`));

const times = {};
let sizes;
for (let round = 0; round < ROUNDS; round += 1) {
  const load = busy();
  if (load > 0.15 && !process.env.BENCH_BUSY) {
    console.error(`Other programs are using ${Math.round(load * 100)}% of this machine: the times would be wrong, and nothing was written.`);
    process.exit(1);
  }
  const run = JSON.parse(execFileSync(at("../target/release/examples/stages"), [json, SECONDS, ...fonts]));
  sizes = run.sizes;
  for (const [name, t] of Object.entries(run.times)) (times[name] ??= []).push(...t);
}
const t = Object.fromEntries(Object.entries(times).map(([name, all]) => [name, median(all)]));

const LEVELS = [7, 1, 0];
const same = (ms) => LEVELS.map(() => ms);
const stages = [
  ["Read the tree", "TreeFrame", same(t.read)],
  ["Styles", "TreeFrame", same(t.styles)],
  ["Layout", "TreeFrame, Fonts", same(t.layout)],
  ["Paint", "TreeFrame", same(t.paint)],
  ["Rasterise", "2D-Engine", same(t.rasterise)],
  ["Straight alpha", "Pixels", same(t.pixels - t.rasterise)],
  // Not split in two: Pixels filters less at the low levels, and not at 0.
  ["PNG", "Pixels, Compress", LEVELS.map((l) => t[`encode${l}`])],
];
const sum = LEVELS.map((_, i) => stages.reduce((all, [, , ms]) => all + ms[i], 0));
const whole = LEVELS.map((l) => t[`whole${l}`]);
const round3 = (ms) => Number(ms.toPrecision(3));

const rows = [...stages, ["Sum", "", sum], ["Measured in one call", "", whole]];
console.log(["| Stage | Whose |", ...LEVELS.map((l) => ` level ${l} |`)].join(""));
console.log("| --- | --- | ---: | ---: | ---: |");
for (const [name, owner, ms] of rows) {
  console.log(`| ${name} | ${owner} | ${ms.map((v) => `${round3(v)} ms`).join(" | ")} |`);
}
console.log(`| Pixels alone, with a kept \`Renderer\` | | ${LEVELS.map(() => `${round3(t.kept)} ms`).join(" | ")} |`);
console.log(`| Pixels alone, with a new one | | ${LEVELS.map(() => `${round3(t.pixels)} ms`).join(" | ")} |`);
console.log(`| File | | ${LEVELS.map((l) => `${Math.round(sizes[[0, 1, 7].indexOf(l)] / 1000)} kB`).join(" | ")} |`);

writeFileSync(
  at("./stages.json"),
  `${JSON.stringify(
    {
      machine: { cpu: cpus()[0].model, date: new Date().toISOString().slice(0, 10) },
      rounds: times.read.length,
      levels: LEVELS,
      bytes: LEVELS.map((l) => sizes[[0, 1, 7].indexOf(l)]),
      pixels: { newRenderer: round3(t.pixels), keptRenderer: round3(t.kept) },
      stages: rows.map(([name, owner, ms]) => ({ name, owner, ms: ms.map(round3) })),
    },
    null,
    2,
  )}\n`,
);
