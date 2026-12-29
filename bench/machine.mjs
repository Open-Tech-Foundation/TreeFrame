// What the benchmarks share: is the machine quiet, and the median.
import { cpus } from "node:os";

/// The share of the machine other programs are using.
export function busy() {
  const sum = (c) => Object.values(c.times).reduce((a, b) => a + b, 0);
  const read = () => cpus().reduce(([t, i], c) => [t + sum(c), i + c.times.idle], [0, 0]);
  const [t0, i0] = read();
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 2000);
  const [t1, i1] = read();
  return 1 - (i1 - i0) / (t1 - t0);
}

export const median = (times) => [...times].sort((a, b) => a - b)[times.length >> 1];
