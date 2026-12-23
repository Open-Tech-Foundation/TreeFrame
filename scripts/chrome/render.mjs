// Renders the golden documents in Chrome as the HTML a browser template
// would be: the same tree, styled by the pinned Tailwind (scripts/tailwind),
// in the tests' font. `html_documents` in tests/golden.rs writes the trees;
// `html_rasters_match_the_goldens` compares the screenshots.
//
//   node render.mjs <directory of name.json files> <output directory>
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const tailwind = resolve(here, '../tailwind');
const { compile } = await import(
  pathToFileURL(join(tailwind, 'node_modules/@tailwindcss/node/dist/index.mjs')).href
);
const [input, output] = process.argv.slice(2).map((p) => resolve(p));
const chrome = process.env.CHROME;
const run = promisify(execFile);

const font = await readFile(resolve(here, '../../crates/otf-typeset/tests/fonts/Cantarell-VF.otf'));
const VOID = new Set(['img', 'br', 'hr', 'col']);
// CSS properties whose bare numbers are not lengths.
const UNITLESS = new Set([
  'fontWeight', 'lineHeight', 'opacity', 'flexGrow', 'flexShrink', 'flex', 'zIndex', 'orphans',
  'widows', 'order', 'scale',
]);
const ATTRIBUTES = {
  className: 'class', id: 'id', dir: 'dir', lang: 'lang', href: 'href', alt: 'alt',
  colSpan: 'colspan', colspan: 'colspan', rowSpan: 'rowspan', rowspan: 'rowspan', scope: 'scope',
};
const escape = (s) =>
  String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const kebab = (s) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

// A mask names its image by key.
const urls = (css, images) =>
  Object.entries(images).reduce((t, [key, data]) => t.replaceAll(`url(${key})`, `url(${data})`), css);

function html(node, images, classes, svg = false) {
  if (node.type === '#text') return escape(node.text);
  if (node.type === 'PageNumber' || node.type === 'PageCount') return '1';
  let out = `<${node.type}`;
  for (const [key, value] of Object.entries(node)) {
    if (['type', 'children', 'style', 'src'].includes(key)) continue;
    if (key === 'className') for (const c of value.split(/\s+/)) classes.add(c);
    const name = ATTRIBUTES[key] ?? (svg || node.type === 'svg' ? (key === 'viewBox' ? key : kebab(key)) : key);
    out += ` ${name}="${escape(value)}"`;
  }
  if (node.src) out += ` src="${images[node.src] ?? ''}"`;
  if (node.style) {
    const css = Object.entries(node.style).map(([key, value]) => {
      const text = typeof value === 'number' && !UNITLESS.has(key) ? `${value}px` : value;
      return `${kebab(key)}: ${text}`;
    });
    out += ` style="${escape(urls(css.join('; '), images))}"`;
  }
  out += '>';
  if (VOID.has(node.type)) return out;
  const inner = (node.children ?? []).map((c) => html(c, images, classes, svg || node.type === 'svg'));
  return `${out}${inner.join('')}</${node.type}>`;
}

async function page({ tree, width, height, base, dark, images }) {
  const classes = new Set();
  const body = html(tree, images, classes);
  const source = [
    '@layer theme, base, components, utilities;',
    '@import "tailwindcss/theme" layer(theme);',
    base === 'tailwind' ? '@import "tailwindcss/preflight" layer(base);' : '',
    '@import "tailwindcss/utilities" layer(utilities);',
    '@custom-variant dark (&:where(.dark, .dark *));',
    '@theme { --font-sans: Cantarell; --font-serif: Cantarell; --font-mono: Cantarell; }',
  ].join('\n');
  const compiled = await compile(source, { base: tailwind, onDependency() {} });
  const css = urls(compiled.build([...classes]), images);
  return `<!doctype html><html${dark ? ' class="dark"' : ''}><meta charset="utf-8"><style>
@font-face { font-family: Cantarell; font-weight: 100 900; src: url(data:font/otf;base64,${font.toString('base64')}); }
${css}
html, body { margin: 0; width: ${width}px; height: ${height}px; overflow: hidden; background: white; }
html { font-family: Cantarell; }
</style><body>${body}</body></html>`;
}

const work = await mkdtemp(join(tmpdir(), 'otf-chrome-'));
try {
  const names = (await readdir(input)).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5));
  const queue = [...names];
  const worker = async (id) => {
    for (let name = queue.shift(); name; name = queue.shift()) {
      const document = JSON.parse(await readFile(join(input, `${name}.json`), 'utf8'));
      const file = join(output, `${name}.html`);
      await writeFile(file, await page(document));
      await run(chrome, [
        '--headless=new', '--disable-gpu', '--no-sandbox', '--hide-scrollbars',
        `--user-data-dir=${join(work, String(id))}`, '--force-device-scale-factor=1',
        `--window-size=${Math.ceil(document.width)},${Math.ceil(document.height)}`,
        `--screenshot=${join(output, `${name}.png`)}`, pathToFileURL(file).href,
      ]);
    }
  };
  await Promise.all([0, 1, 2, 3].map(worker));
  console.log(`${names.length} documents rendered by Chrome`);
} finally {
  await rm(work, { recursive: true, force: true });
}
