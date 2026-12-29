// Renders docs/branding/charter.md to charter.pdf with a headless Chromium.
// Usage: CHROME=/path/to/chromium node scripts/charter-pdf.mjs
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { marked } from 'marked';

const branding = fileURLToPath(new URL('../docs/branding/', import.meta.url));
const require = createRequire(import.meta.url);
const inter = dirname(require.resolve('@fontsource/inter/package.json'));
const fonts = ['400', '700']
  .map(
    weight => `@font-face { font-family: Charter; font-weight: ${weight};
  src: url('${pathToFileURL(join(inter, `files/inter-latin-${weight}-normal.woff2`))}'); }`,
  )
  .join('\n');
const html = `<!doctype html><html lang="en"><meta charset="utf-8"><title>Salokino graphic charter</title><style>
${fonts}
@page { size: A4; margin: 12mm 14mm; }
body { font: 9pt/1.4 Charter, sans-serif; color: #16181c; margin: 0; }
h1 { font-size: 17pt; margin: 0 0 4pt; } h2 { font-size: 11.5pt; margin: 9pt 0 3pt; }
h1, h2 { break-after: avoid; }
p, ul { margin: 3pt 0; } ul { padding-left: 14pt; }
table { border-collapse: collapse; width: 100%; margin: 4pt 0; }
th, td { border-bottom: 0.5pt solid #c5cad1; padding: 1pt 5pt 1pt 0; text-align: left; }
tr { break-inside: avoid; }
code { font-size: 8pt; }
a { color: inherit; }
</style>${marked.parse(readFileSync(join(branding, 'charter.md'), 'utf8'))}`;

const directory = mkdtempSync(join(tmpdir(), 'charter-'));
try {
  const page = join(directory, 'charter.html');
  writeFileSync(page, html);
  execFileSync(
    process.env.CHROME ?? 'chromium',
    [
      '--headless',
      '--no-sandbox',
      '--allow-file-access-from-files',
      '--no-pdf-header-footer',
      `--print-to-pdf=${join(branding, 'charter.pdf')}`,
      pathToFileURL(page).href,
    ],
    // Chromium logs harmless D-Bus errors; a failure still throws.
    { stdio: 'ignore' },
  );
} finally {
  rmSync(directory, { recursive: true, force: true });
}
