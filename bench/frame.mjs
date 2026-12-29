// `tsr bench:frame`: the time a new frame of an interface takes after a small
// change, stage by stage. Prints a table and writes bench/frame.json. It sets
// no target.
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { busy, median } from "./machine.mjs";
import { screen } from "./screen.mjs";

const at = (p) => fileURLToPath(new URL(p, import.meta.url));
const ROUNDS = 3;
const SECONDS = "6";

mkdirSync(at("../target/bench/"), { recursive: true });
const json = at("../target/bench/screen.json");
writeFileSync(json, JSON.stringify(screen));

const times = {};
let about;
for (let round = 0; round < ROUNDS; round += 1) {
  const load = busy();
  if (load > 0.15 && !process.env.BENCH_BUSY) {
    console.error(`Other programs are using ${Math.round(load * 100)}% of this machine: the times would be wrong, and nothing was written.`);
    process.exit(1);
  }
  const run = JSON.parse(execFileSync(at("../target/release/examples/frame"), [json, SECONDS]));
  about = { nodes: run.nodes, width: run.width, height: run.height };
  for (const [name, t] of Object.entries(run.times)) (times[name] ??= []).push(...t);
}

const NAMES = {
  update: "Update (`Document::apply`)",
  styles: "Styles",
  layout: "Layout",
  paint: "Paint",
  access: "Accessibility tree",
  compose: "`Document::compose`, in one call",
};
const round3 = (ms) => Number(ms.toPrecision(3));
const p95 = (all) => [...all].sort((a, b) => a - b)[Math.floor(all.length * 0.95)];
const stages = Object.entries(NAMES).map(([key, name]) => ({
  name,
  ms: round3(median(times[key])),
  p95: round3(p95(times[key])),
}));
console.log(`${about.nodes} nodes, ${about.width} × ${about.height} px, ${times.update.length} frames\n`);
console.log("| Stage | Median | 95th percentile |\n| --- | ---: | ---: |");
for (const { name, ms, p95 } of stages) console.log(`| ${name} | ${ms} ms | ${p95} ms |`);

writeFileSync(
  at("./frame.json"),
  `${JSON.stringify(
    {
      machine: { cpu: cpus()[0].model, date: new Date().toISOString().slice(0, 10) },
      ...about,
      frames: times.update.length,
      stages,
    },
    null,
    2,
  )}\n`,
);
