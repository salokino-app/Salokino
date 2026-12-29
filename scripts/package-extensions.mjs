// Builds the delivered extensions, or one extension folder of your own, and
// writes the packages and the local catalogue
// (docs/architecture/extension-package.md).
// Usage: node scripts/package-extensions.mjs [output-folder]
//        node scripts/package-extensions.mjs [output-folder] --extension <folder>
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { crc32, deflateRawSync } from 'node:zlib';

const EXTENSIONS = ['internet-archive', 'tvmaze', 'sleep-timer'];
const root = fileURLToPath(new URL('..', import.meta.url));
const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { extension: { type: 'string' } },
});
const own = values.extension && resolve(values.extension);
const output = resolve(
  positionals[0] ?? join(own ?? join(root, 'extensions'), 'dist'),
);
const folders = own
  ? [own]
  : EXTENSIONS.map(folder => join(root, 'extensions', folder));
const manifestPath = join(own ?? join(root, 'extensions'), 'Cargo.toml');
const target = resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');

/** A ZIP of the two files, with no timestamp so that builds can be compared. */
function zip(files) {
  const locals = [];
  const central = [];
  let offset = 0;
  for (const [name, data] of files) {
    const bytes = Buffer.from(name);
    const packed = deflateRawSync(data);
    // Version 2.0, no flags, deflate, 1 January 1980.
    const common = Buffer.alloc(26);
    common.writeUInt16LE(20, 0);
    common.writeUInt16LE(8, 4);
    common.writeUInt16LE(0x21, 8);
    common.writeUInt32LE(crc32(data), 10);
    common.writeUInt32LE(packed.length, 14);
    common.writeUInt32LE(data.length, 18);
    common.writeUInt16LE(bytes.length, 22);
    const local = Buffer.concat([
      Buffer.from('PK\x03\x04'),
      common,
      bytes,
      packed,
    ]);
    const tail = Buffer.alloc(14);
    tail.writeUInt32LE(offset, 10);
    central.push(
      Buffer.concat([Buffer.from('PK\x01\x02\x14\x00'), common, tail, bytes]),
    );
    locals.push(local);
    offset += local.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06');
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, directory, end]);
}

execFileSync(
  process.env.CARGO ?? 'cargo',
  [
    'build',
    '--release',
    '--locked',
    '--target',
    'wasm32-unknown-unknown',
    '--manifest-path',
    manifestPath,
    '--target-dir',
    target,
  ],
  { stdio: 'inherit' },
);

mkdirSync(output, { recursive: true });
const packages = folders.map(folder => {
  const json = readFileSync(join(folder, 'manifest.json'));
  const manifest = JSON.parse(json);
  const module = readFileSync(
    join(target, 'wasm32-unknown-unknown/release', manifest.entry),
  );
  const archive = zip([
    ['manifest.json', json],
    [manifest.entry, module],
  ]);
  const file = `${basename(folder)}-${manifest.version}.zip`;
  writeFileSync(join(output, file), archive);
  const { id, name, version, description, permissions } = manifest;
  const sha256 = createHash('sha256').update(archive).digest('hex');
  return { file, id, name, version, description, permissions, sha256 };
});
writeFileSync(
  join(output, 'index.json'),
  JSON.stringify({ packages }, null, 2) + '\n',
);
console.log(`Catalogue written to ${output}`);
