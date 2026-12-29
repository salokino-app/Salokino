// Recomputes every contrast ratio of the graphic charter and of its colour
// families (WCAG 2.x), and fails on a wrong or insufficient value.
import { readFileSync } from 'node:fs';

const read = path =>
  readFileSync(new URL('../' + path, import.meta.url), 'utf8');

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map(at => {
    const c = parseInt(hex.slice(at, at + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(a, b) {
  const [low, high] = [luminance(a), luminance(b)].toSorted((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

const failures = [];
let checked = 0;
function check(label, foreground, background, minimum, stated) {
  checked++;
  const value = ratio(foreground, background);
  if (value < minimum)
    failures.push(`${label}: ${value.toFixed(2)}:1 is under ${minimum}:1`);
  if (stated && value.toFixed(1) !== stated)
    failures.push(`${label}: stated ${stated}:1, is ${value.toFixed(1)}:1`);
}

const pair = /`(#\w{6})` on `(#\w{6})` \| ([\d.]+):1( \(non-text\))?/g;
for (const [, foreground, background, stated, nonText] of read(
  'docs/branding/charter.md',
).matchAll(pair))
  check(
    `charter ${foreground} on ${background}`,
    foreground,
    background,
    nonText ? 3 : 4.5,
    stated,
  );
if (checked === 0) failures.push('no pair found in the charter');

// The pairs listed for each family in docs/branding/themes/index.html.
const pairs = [
  ['text', 'bg', 4.5],
  ['muted', 'bg', 4.5],
  ['text', 'surface', 4.5],
  ['muted', 'surface', 4.5],
  ['text', 'surfaceFocus', 4.5],
  ['text', 'panel', 4.5],
  ['accent', 'bg', 4.5],
  ['accent2', 'bg', 3],
  ['onAccent', 'accent', 4.5],
  ['focus', 'bg', 3],
  ['focus', 'surface', 3],
  ['error', 'bg', 4.5],
];
const families = JSON.parse(read('docs/branding/themes/themes.json'));
for (const [name, dark] of Object.entries(families))
  for (const [variant, colours] of [
    ['dark', dark],
    ['light', dark.light],
  ])
    for (const [foreground, background, minimum] of pairs)
      check(
        `${name} ${variant} ${foreground}/${background}`,
        colours[foreground],
        colours[background],
        minimum,
      );

console.log(`${checked} contrast pairs checked, ${failures.length} failed`);
if (failures.length) {
  console.error(failures.join('\n'));
  process.exitCode = 1;
}
