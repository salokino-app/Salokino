// Measures the budgets of ADR-022 and writes a report.
//
//   node scripts/performance/run.mjs [--ui [--no-posters]] [--out performance-results]
//
// Without --ui: the local scan of a 1,000-file library (any desktop OS).
// With --ui (Linux): also the release application on a library of 1,000 films.
// Needs `pnpm --filter desktop-app tauri build --no-bundle`, ffmpeg,
// webkit2gtk-driver and a display (`xvfb-run -a` without one).
//
// Exits with 1 when a budget is exceeded, after writing the report.
import { execFileSync } from 'node:child_process';
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import {
  arch,
  cpus,
  loadavg,
  platform,
  release,
  tmpdir,
  totalmem,
} from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { write } from './generate-corpus.mjs';
import { measureUi } from './measure-ui.mjs';

const { values } = parseArgs({
  options: {
    ui: { type: 'boolean', default: false },
    // To tell how much of the memory the artwork takes.
    'no-posters': { type: 'boolean', default: false },
    out: { type: 'string', default: 'performance-results' },
  },
});
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const out = resolve(values.out);
mkdirSync(out, { recursive: true });
const work = mkdtempSync(join(tmpdir(), 'salokino-perf-'));

const command = (name, args) => {
  try {
    return execFileSync(name, args, { encoding: 'utf8' }).trim().split('\n')[0];
  } catch {
    return 'unknown';
  }
};

function scan(corpus, data, extra = {}) {
  const results = join(work, 'scan.json');
  execFileSync(
    'cargo',
    ['test', '--release', '--locked', '-p', 'desktop-app', '--lib', '--',
      '--ignored', '--exact', 'library::performance::measure_scans', '--nocapture'],
    {
      cwd: root,
      stdio: ['ignore', 'inherit', 'inherit'],
      env: {
        ...process.env,
        SALOKINO_PERF_CORPUS: corpus,
        SALOKINO_PERF_DATA: data,
        SALOKINO_PERF_OUT: results,
        ...extra,
      },
    },
  ); // prettier-ignore
  return JSON.parse(readFileSync(results, 'utf8'));
}

async function ui() {
  const corpus = join(work, 'ui-corpus');
  write(corpus, { films: 999, episodes: 0, tracks: 0 });
  // A real clip, so that playback decodes something.
  const video = join(corpus, 'Films', 'Playback Sample (2000).mp4');
  execFileSync('ffmpeg', [
    '-y', '-loglevel', 'error',
    '-f', 'lavfi', '-i', 'testsrc2=size=1280x720:rate=30:duration=60',
    '-f', 'lavfi', '-i', 'sine=frequency=440:duration=60',
    '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', video,
  ]); // prettier-ignore
  const poster = join(work, 'poster.jpg');
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'lavfi', '-i',
    'testsrc2=size=342x513', '-frames:v', '1', poster]); // prettier-ignore

  const home = join(work, 'home');
  const data = join(home, 'com.salokino.desktop');
  scan(
    corpus,
    data,
    values['no-posters'] ? {} : { SALOKINO_PERF_POSTER: poster },
  );
  const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
  return measureUi({
    binary: join(target, 'release', 'desktop-app'),
    video,
    posters: !values['no-posters'],
    env: {
      ...process.env,
      XDG_DATA_HOME: home,
      TAURI_WEBVIEW_AUTOMATION: 'true',
      SALOKINO_MUSIC_ENRICHMENT: 'off',
      TMDB_API_KEY: '',
    },
  });
}

const loadBefore = loadavg();
const corpus = join(work, 'corpus');
const manifest = write(corpus, { films: 400, episodes: 300, tracks: 300 });
const results = {
  date: new Date().toISOString(),
  commit: command('git', ['-C', root, 'rev-parse', '--short', 'HEAD']),
  machine: {
    os: `${platform()} ${release()} ${arch()}`,
    cpu: `${cpus().length} x ${cpus()[0].model}`,
    memoryGiB: Math.round(totalmem() / 2 ** 30),
    rustc: command('rustc', ['--version']),
    node: process.version,
    ...(values.ui && {
      webkitgtk: command('pkg-config', ['--modversion', 'webkit2gtk-4.1']),
      libmpv: command('pkg-config', ['--modversion', 'mpv']),
    }),
  },
  corpus: manifest,
  posters: values.ui ? !values['no-posters'] : undefined,
  scan: scan(corpus, join(work, 'data')),
  ui: values.ui ? await ui() : undefined,
};
results.machine.load = { before: loadBefore, after: loadavg() };
rmSync(work, { recursive: true, force: true });

const s = results.scan;
const u = results.ui;
const ms = value => `${value.toFixed(value < 100 ? 1 : 0)} ms`;
const range = v => `${ms(v.median)} (${ms(v.min)} to ${ms(v.max)})`;
const p95 = v => `${ms(v.median)}, p95 ${ms(v.p95)}, ${v.samples} samples`;
// The budgets say MB; 1 MB is taken as 10^6 bytes, the stricter reading.
const under = (v, mb) => v.pss * 1.048576 < mb;
const mib = v =>
  `${v.pss.toFixed(0)} MiB PSS (${v.rss.toFixed(0)} MiB summed RSS)`;
// [measure, result, budget text, within budget?]
const rows = [
  ['Initial local scan, 1,000 files', range(s.initialScanMs), '< 30 s', s.initialScanMs.median < 30_000],
  ['Unchanged rescan', range(s.unchangedRescanMs), '< 3 s', s.unchangedRescanMs.median < 3_000],
  ['Rescan with 10 changed files', range(s.changedRescanMs), 'none'],
  [`Browse query, ${s.videos} videos`, range(s.browseQueryMs), 'none'],
]; // prettier-ignore
if (u) {
  const startup = u.startupToPickerMs.median + u.pickerToHomeMs.median;
  rows.push(
    ['Start to profile picker', range(u.startupToPickerMs), 'see next rows'],
    ['Picker to home', range(u.pickerToHomeMs), 'see next row'],
    ['Start to home, without the time to choose', ms(startup), '< 5 s', startup < 5_000],
    ['Focus move on home', p95(u.homeFocusMs), '< 100 ms', u.homeFocusMs.p95 < 100],
    [`Open the grid of ${u.gridTiles} films`, ms(u.openGridMs), 'none'],
    ...(results.posters ? [['Visible posters of the grid loaded', ms(u.visibleArtworkMs), 'none']] : []),
    ['Focus right in the grid', p95(u.gridFocusRightMs), '< 100 ms', u.gridFocusRightMs.p95 < 100],
    ['Focus down in the grid', p95(u.gridFocusDownMs), '< 100 ms', u.gridFocusDownMs.p95 < 100],
    ['Frame interval while scrolling the grid', p95(u.scrollFrameMs), 'smooth (no number)'],
    ['Memory on home', mib(u.memoryHomeMiB), '< 300 MB', under(u.memoryHomeMiB, 300)],
    ['Memory after browsing', mib(u.memoryBrowsingMiB), '< 500 MB', under(u.memoryBrowsingMiB, 500)],
  ); // prettier-ignore
  if (u.memoryPlaybackMiB)
    rows.push(['Memory during 720p playback', mib(u.memoryPlaybackMiB), '< 500 MB', under(u.memoryPlaybackMiB, 500)]); // prettier-ignore
}
const verdict = ok => (ok === undefined ? '' : ok ? 'within' : 'EXCEEDED');
const report = [
  `Commit ${results.commit}, ${results.date}`,
  '',
  ...Object.entries(results.machine).map(([k, v]) => `- ${k}: ${typeof v === 'object' ? JSON.stringify(v) : v}`),
  `- corpus: ${manifest.files} files, SHA-256 ${manifest.sha256}`,
  `- scan runs: ${s.runs} (median, then range)`,
  '',
  '| Measure | Result | Budget | Verdict |',
  '| --- | --- | --- | --- |',
  ...rows.map(([name, value, budget, ok]) => `| ${name} | ${value} | ${budget} | ${verdict(ok)} |`),
  '',
].join('\n'); // prettier-ignore
writeFileSync(join(out, 'results.json'), JSON.stringify(results, null, 2));
writeFileSync(join(out, 'report.md'), report);
console.log(report);
if (rows.some(row => row[3] === false)) process.exitCode = 1;
