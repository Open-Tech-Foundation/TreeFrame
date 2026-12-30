// How Chrome prints what Typeset's tests write as PDFs, against those PDFs
// from `tsr typeset:check`, which must have run: the top of each line of ink,
// on each page, within TOLERANCE. And where Chrome puts a table's header,
// rows and footer on each page, which tests/breaks.rs of
// otf-treeframe-layout has as numbers.
//
//   node scripts/chrome/print.mjs
//
// Needs Chrome or Chromium (CHROME says where) and pdftoppm (poppler).
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const written = join(root, 'target/typeset-check/target-after/tmp/verapdf');
// CSS px. The PDF of ours does not move a line that starts between two
// pixels to one, as Chrome does.
const TOLERANCE = 0.6;
const SCALE = 8;

const font = readFileSync(join(root, 'crates/otf-treeframe/tests/fonts/Cantarell-VF.otf')).toString('base64');
const dot = '<svg width="4" height="4" style="background:red"></svg>';
const CSS = `@font-face { font-family: Cantarell; font-weight: 100 900; src: url(data:font/otf;base64,${font}); }
  * { print-color-adjust: exact; } html { font: 16px Cantarell; } body { margin: 0; }`;

// FINE and the headed table of Typeset's tests/accessible.rs.
const small = `<h1>Title</h1><p>See <a href="https://example.org/">this</a></p><ul><li>Item</li></ul>${dot}
  <table><caption>Sales</caption><thead><tr><th>Tea</th></tr></thead><tbody><tr><td>3</td></tr></tbody></table>`;
const heads = ['Qa', '<div>Qb</div>', `<div>${dot}</div>`].map((h) => `<th>${h}</th>`).join('');
const headed = `<table><thead><tr>${heads}</tr></thead><tbody>${
  Array.from({ length: 40 }, (_, i) => `<tr><td colspan="3">r${i}</td></tr>`).join('')}</tbody></table>`;

const bar = (colour, height) => `<tr><td><div style="width: 50px; height: ${height}px; background: ${colour}"></div></td></tr>`;
const bars = (head, foot) => `<style>table { border-spacing: 6px; } td { padding: 0; } tr { break-inside: avoid; }</style>
  <table>${head ? `<thead>${bar('red', 20)}</thead>` : ''}<tbody>${bar('green', 40).repeat(9)}</tbody>${
    foot ? `<tfoot>${bar('blue', 20)}</tfoot>` : ''}</table>`;

const dir = mkdtempSync(join(tmpdir(), 'otf-chrome-'));

function print(body, side) {
  const [html, pdf] = [join(dir, 'page.html'), join(dir, 'page.pdf')];
  writeFileSync(html, `<!doctype html><meta charset="utf-8"><style>${CSS} @page { size: ${side}px; margin: 0; }</style>${body}`);
  execFileSync(process.env.CHROME || 'google-chrome', [
    '--headless=new', '--disable-gpu', '--no-sandbox', `--user-data-dir=${join(dir, 'profile')}`,
    '--no-pdf-header-footer', `--print-to-pdf=${pdf}`, `file://${html}`,
  ], { stdio: 'ignore' });
  return pdf;
}

/// The runs of rows with ink in the first `width` px of each page: [top, bottom].
function ink(pdf, width) {
  const ppm = execFileSync('pdftoppm', ['-r', String(96 * SCALE), '-gray', pdf], { maxBuffer: 1 << 30 });
  const pages = [];
  for (let at = 0; at < ppm.length;) {
    const [head, w, h] = /^P5\s(\d+) (\d+)\s\d+\s/.exec(ppm.subarray(at, at + 40).toString('latin1'));
    at += head.length;
    const runs = [];
    for (let y = 0; y < h; y += 1) {
      const row = ppm.subarray(at + y * w, at + y * w + Math.min(w, width * SCALE));
      if (!row.some((v) => v < 160)) continue;
      if (runs.length && runs.at(-1)[1] === y) runs.at(-1)[1] = y + 1;
      else runs.push([y, y + 1]);
    }
    pages.push(runs.map((run) => run.map((y) => y / SCALE)));
    at += w * h;
  }
  return pages;
}

let failed = false;
try {
  for (const [name, body, width] of [['2a/pass-small', small, 400], ['ua1/pass-repeated-header', headed, 24]]) {
    const ours = join(written, `${name}.pdf`);
    if (!existsSync(ours)) throw new Error(`no ${ours}: run \`tsr typeset:check\` first`);
    const [theirs, found] = [ink(print(body, 400), width), ink(ours, width)];
    if (theirs.length !== found.length) throw new Error(`${name}: ${found.length} pages, Chrome's ${theirs.length}`);
    theirs.forEach((lines, page) => {
      const off = lines.map(([top], i) => Math.abs((found[page][i]?.[0] ?? Infinity) - top));
      const most = Math.max(...off);
      const same = lines.length === found[page].length && most <= TOLERANCE;
      failed ||= !same;
      console.log(`${same ? '✓' : '✗'} ${name}, page ${page + 1}: ${found[page].length} lines, Chrome's ${lines.length}; at most ${most.toFixed(2)} px off`);
    });
  }
  for (const [name, head, foot] of [['header and footer', true, true], ['header', true, false], ['footer', false, true]]) {
    const pages = ink(print(bars(head, foot), 200), 50);
    console.log(`${name}: tops ${pages.map((runs) => runs.map(([top]) => top).join(' ')).join(' | ')}`);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
process.exitCode = failed ? 1 : 0;
