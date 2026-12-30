// `tsr bench`: the time and the memory TreeFrame and other libraries take for
// the same templates. Writes bench/results.json, and the README's table from it.
// Linux only, for the memory.
//
//   node run.mjs            measure, then write both
//   node run.mjs --readme   write the README's table from results.json
//   node run.mjs --check    fail if the README is not what results.json gives
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { busy, median } from "./machine.mjs";
import { templates, toElements, toTreeFrame } from "./templates.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const RESULTS = at("./results.json");
const README = at("../README.md");
const OUT = at("../target/bench/");
const SECONDS = "1";
const ROUNDS = 3;
// The peak memory of a process that makes so many images, one after another.
const COUNTS = [1, 100];
const PROCESSES = 5;
const RUNS = {
  card: ["treeframe", "takumi-rust", "takumi", "satori"],
};
const pins = JSON.parse(readFileSync(at("./package.json"), "utf8")).dependencies;
const fonts = [400, 700].map((w) => at(`./node_modules/@fontsource/noto-sans/files/noto-sans-latin-${w}-normal.woff`));
const NAMES = {
  treeframe: "TreeFrame",
  "takumi-rust": `Takumi ${pins["@takumi-rs/core"]}`,
  takumi: `Takumi ${pins["@takumi-rs/core"]}`,
  satori: `Satori ${pins.satori} + resvg-js ${pins["@resvg/resvg-js"]}`,
};
// Those that are Rust programs; the others run in Node.
const RUST = {
  treeframe: at("../target/release/examples/bench"),
  "takumi-rust": at("../target/bench-takumi/release/bench-takumi"),
};
if (!readFileSync(at("./takumi/Cargo.toml"), "utf8").includes(`takumi = "=${pins["@takumi-rs/core"]}"`)) {
  throw new Error("bench/takumi/Cargo.toml and bench/package.json have other versions of Takumi");
}

// One process of its own: for `seconds`, or for a number of images (`100x`).
function run(engine, template, json, seconds, out) {
  const [command, args] =
    engine in RUST
      ? [RUST[engine], [json, seconds, out, ...fonts]]
      : [process.execPath, [at("./engine.mjs"), engine, template, seconds, out]];
  return JSON.parse(execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 }));
}

async function measure() {
  const { fromJsx } = await import("@takumi-rs/helpers/jsx");
  mkdirSync(OUT, { recursive: true });
  const runs = [];
  for (const [template, engines] of Object.entries(RUNS)) {
    const { tree } = templates[template];
    const trees = { treeframe: toTreeFrame(tree), "takumi-rust": (await fromJsx(toElements(tree))).node };
    for (const engine of engines) {
      const json = `${OUT}${template}-${engine}.json`;
      if (engine in RUST) writeFileSync(json, JSON.stringify(trees[engine]));
      runs.push({ template, engine, json, times: [] });
    }
  }
  // Rounds, so that a slow moment does not fall on one library alone.
  for (let round = 0; round < ROUNDS; round += 1) {
    const load = busy();
    if (load > 0.15 && !process.env.BENCH_BUSY) {
      console.error(`Other programs are using ${Math.round(load * 100)}% of this machine: the times would be wrong, and nothing was written.`);
      process.exit(1);
    }
    for (const one of runs) {
      const { template, engine, json } = one;
      const { times, bytes } = run(engine, template, json, SECONDS, `${OUT}${template}-${engine}.png`);
      one.times.push(...times);
      one.bytes = bytes;
    }
  }
  const peak = (engine, template, json, count) =>
    median(Array.from({ length: PROCESSES }, () => run(engine, template, json, `${count}x`, `${OUT}memory-${engine}.png`).peak));
  const node = peak("none", "card", "", 0);
  const rows = runs.map(({ template, engine, json, times, bytes }) => {
    const { name } = templates[template];
    const row = { template: name, engine: NAMES[engine], from: engine in RUST ? "Rust" : "Node", ms: Number(median(times).toPrecision(3)), renders: times.length, peaks: COUNTS.map((n) => peak(engine, template, json, n)), bytes };
    console.log(JSON.stringify(row));
    return row;
  });
  if (process.env.BENCH_BUSY) {
    console.log("BENCH_BUSY is set: nothing written.");
    process.exit(0);
  }
  const version = /^version = "(.*)"/m.exec(readFileSync(at("../Cargo.toml"), "utf8"))[1];
  const machine = { cpu: cpus()[0].model.trim(), node: process.version, treeframe: version, date: new Date().toISOString().slice(0, 10) };
  writeFileSync(RESULTS, `${JSON.stringify({ machine, counts: COUNTS, node, rows }, null, 2)}\n`);
}

function block({ machine, counts, node, rows }) {
  const mb = (kb) => `${(kb / 1000).toFixed(kb < 100_000 ? 1 : 0)} MB`;
  const ms = (v) => (v < 10 ? v.toFixed(2) : v < 100 ? v.toFixed(1) : Math.round(v).toLocaleString("en"));
  const lines = [
    `| Template | Library | Called from | Median time | ${counts.map((n) => `Peak memory, ${n} image${n === 1 ? "" : "s"}`).join(" | ")} | File |`,
    `| --- | --- | --- | ---: |${" ---: |".repeat(counts.length + 1)}`,
  ];
  let last;
  for (const r of rows) {
    const name = r.engine === "TreeFrame" ? "**TreeFrame**" : r.engine;
    lines.push(`| ${r.template === last ? "" : r.template} | ${name} | ${r.from} | ${ms(r.ms)} ms | ${r.peaks.map(mb).join(" | ")} | ${Math.round(r.bytes / 1000).toLocaleString("en")} kB |`);
    last = r.template;
  }
  lines.push("", `Memory is the whole process's. Of those called from Node, ${mb(node)} is Node by itself.`, "", `Measured ${machine.date} on ${machine.cpu}, Node ${machine.node}.`);
  return lines.join("\n");
}

const mode = process.argv[2];
if (!mode) await measure();
const before = readFileSync(README, "utf8");
const marks = /(<!-- bench:start[^>]*-->\n)[\s\S]*?(\n<!-- bench:end -->)/;
if (!marks.test(before)) throw new Error("README.md has no bench markers");
const after = before.replace(marks, (_, a, b) => a + block(JSON.parse(readFileSync(RESULTS, "utf8"))) + b);
if (mode === "--check") {
  if (after !== before) {
    console.error("README.md's speed and memory table is not what bench/results.json gives: run `node bench/run.mjs --readme`");
    process.exit(1);
  }
  console.log("✓ README.md speed and memory table");
} else {
  writeFileSync(README, after);
}
