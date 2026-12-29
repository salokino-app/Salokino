// Writes a deterministic synthetic media library (ADR-022): the same options
// always give the same paths, bytes and modification times.
//
//   node scripts/performance/generate-corpus.mjs <empty-folder>
//     [--films 400] [--episodes 300] [--tracks 300]
//
// Videos are placeholders that only the file scan can use. Tracks are silent
// MP3 files with ID3v2.3 tags, so tag reading does real work.
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, utimesSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const WORDS = [
  'Amber', 'Harbour', 'Silent', 'Orchard', 'Winter', 'Signal', 'Paper',
  'Lantern', 'Copper', 'River', 'Northern', 'Garden', 'Falling', 'Atlas',
  'Glass', 'Meadow',
]; // prettier-ignore
// A fixed time: a scan compares modification times.
const MTIME = new Date('2026-01-01T00:00:00Z');

const pad = n => String(n).padStart(2, '0');
const name = n =>
  `${WORDS[n % WORDS.length]} ${WORDS[(n * 7 + 3) % WORDS.length]} ${n}`;

function frame(id, text) {
  const body = Buffer.concat([Buffer.from([0]), Buffer.from(text, 'latin1')]);
  const header = Buffer.alloc(10);
  header.write(id, 0, 'latin1');
  header.writeUInt32BE(body.length, 4);
  return Buffer.concat([header, body]);
}

function mp3(tags) {
  const frames = Buffer.concat(
    Object.entries(tags).map(([id, text]) => frame(id, text)),
  );
  const header = Buffer.from([0x49, 0x44, 0x33, 3, 0, 0, 0, 0, 0, 0]);
  // ID3 stores sizes as four groups of seven bits.
  for (let i = 0; i < 4; i++)
    header[6 + i] = (frames.length >> (7 * (3 - i))) & 0x7f;
  // MPEG-1 layer III, 128 kbit/s, 44.1 kHz: 417 bytes of silence a frame.
  const silence = Buffer.alloc(417);
  silence.set([0xff, 0xfb, 0x90, 0x00]);
  return Buffer.concat([header, frames, ...Array(8).fill(silence)]);
}

export function corpus({ films, episodes, tracks }) {
  const files = [];
  for (let n = 1; n <= films; n++) {
    const title = `${name(n)} (${1950 + (n % 75)})`;
    files.push([`Films/${title}.mp4`, Buffer.from(`video ${n}\n`)]);
  }
  for (let n = 0; n < episodes; n++) {
    const show = name(Math.floor(n / 20) + 1);
    const season = Math.floor((n % 20) / 10) + 1;
    const episode = `S${pad(season)}E${pad((n % 10) + 1)}`;
    files.push([
      `Series/${show}/Season ${pad(season)}/${show} ${episode}.mkv`,
      Buffer.from(`episode ${n}\n`),
    ]);
  }
  for (let n = 0; n < tracks; n++) {
    const artist = name(Math.floor(n / 30) + 1);
    const album = name(Math.floor(n / 10) + 100);
    const number = (n % 10) + 1;
    files.push([
      `Music/${artist}/${album}/${pad(number)} ${name(n)}.mp3`,
      mp3({
        TIT2: name(n),
        TPE1: artist,
        TALB: album,
        TRCK: String(number),
        TYER: String(1970 + (n % 50)),
      }),
    ]);
  }
  return files;
}

export function write(root, options) {
  const digest = createHash('sha256');
  const files = corpus(options);
  for (const [path, bytes] of files) {
    const target = join(root, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, bytes);
    utimesSync(target, MTIME, MTIME);
    digest.update(path).update(bytes);
  }
  return { files: files.length, sha256: digest.digest('hex') };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      films: { type: 'string', default: '400' },
      episodes: { type: 'string', default: '300' },
      tracks: { type: 'string', default: '300' },
    },
  });
  const [root] = positionals;
  if (!root) throw new Error('usage: generate-corpus.mjs <empty-folder>');
  mkdirSync(root, { recursive: true });
  if (readdirSync(root).length) throw new Error(`${root} is not empty`);
  const counts = Object.fromEntries(
    Object.entries(values).map(([key, value]) => [key, Number(value)]),
  );
  console.log(JSON.stringify(write(root, counts)));
}
