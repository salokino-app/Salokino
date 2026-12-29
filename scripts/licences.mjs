// Inventories what the installers ship, from the lockfiles, and fails on a
// licence that is unknown or not accepted next to the GPL-3.0 (ADR-023).
// Needs `pnpm install` first.
//
//   node scripts/licences.mjs                writes docs/legal/dependencies.md
//   node scripts/licences.mjs --check        checks the licences only
//   node scripts/licences.mjs --appdir <dir> writes docs/legal/native-linux.md
//   node scripts/licences.mjs --notices <dir> [--only desktop|mobile]
//                                            writes the notices an installer ships
//
// Not covered, see docs/legal/obligations.md: native libraries (libmpv and what
// it links) and the Android (Maven) libraries.
import { execFileSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const root = fileURLToPath(new URL('..', import.meta.url));

/** Licences that may be combined with a GPL-3.0 program. A new one is a team
 * decision: add it here with the pull request that needs it. */
const ACCEPTED = new Set([
  '0BSD',
  'Apache-2.0',
  'Apache-2.0 WITH LLVM-exception',
  'BlueOak-1.0.0',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'CC0-1.0',
  'CC-BY-4.0',
  'CDLA-Permissive-2.0',
  'GPL-3.0-only',
  'ISC',
  'LGPL-2.1',
  'LGPL-2.1-or-later',
  'MIT',
  'MIT-0',
  'MPL-2.0',
  'OFL-1.1',
  'Python-2.0',
  'Unicode-3.0',
  'Unlicense',
  'Zlib',
]);

/** Whether an SPDX expression leaves at least one accepted choice. */
function accepted(expression) {
  // Old crates write "A/B" for "A OR B".
  const tokens =
    expression
      ?.replaceAll('/', ' OR ')
      .match(/\(|\)|[^\s()]+(?: WITH [^\s()]+)?/g) ?? [];
  let next = 0;
  const atom = () => {
    if (tokens[next] !== '(') return ACCEPTED.has(tokens[next++]);
    next++;
    const value = or();
    next++;
    return value;
  };
  const and = () => {
    let value = atom();
    while (tokens[next] === 'AND') {
      next++;
      value = atom() && value;
    }
    return value;
  };
  const or = () => {
    let value = and();
    while (tokens[next] === 'OR') {
      next++;
      value = and() || value;
    }
    return value;
  };
  const value = or();
  return tokens.length > 0 && next === tokens.length && value;
}

const run = (command, args) =>
  execFileSync(command, args, {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    // pnpm is a .cmd file on Windows.
    shell: process.platform === 'win32' && command === 'pnpm',
  });

function crates(manifest, selection, targets) {
  const meta = JSON.parse(
    run('cargo', ['metadata', '--format-version', '1', '--locked', '--manifest-path', manifest]),
  ); // prettier-ignore
  const packages = new Map(
    meta.packages.map(p => [`${p.name} ${p.version}`, p]),
  );
  const shipped = new Set();
  for (const target of targets) {
    const tree = run('cargo', [
      'tree', '--locked', '--manifest-path', manifest, ...selection,
      '--edges', 'normal', '--target', target, '--prefix', 'none', '--format', '{p}',
    ]); // prettier-ignore
    for (const line of tree.split('\n').filter(Boolean)) {
      const [name, version] = line.split(' ');
      shipped.add(`${name} ${version.slice(1)}`);
    }
  }
  return [...shipped]
    .map(id => packages.get(id))
    .filter(p => p.source)
    .map(p => ({
      name: p.name,
      version: p.version,
      licence: p.license,
      source: p.repository ?? `https://crates.io/crates/${p.name}/${p.version}`,
      folder: dirname(p.manifest_path),
    }));
}

/** `name@version` to folder. pnpm reports paths of its default layout, not of
 * the hoisted one this workspace uses (.npmrc), so the folders are read. */
function installed(modules, found = new Map()) {
  const entries = existsSync(modules) ? readdirSync(modules) : [];
  for (const entry of entries.filter(name => !name.startsWith('.'))) {
    const folder = join(modules, entry);
    if (entry.startsWith('@') && !modules.endsWith(entry)) {
      installed(folder, found);
      continue;
    }
    const manifest = join(folder, 'package.json');
    if (!existsSync(manifest)) continue;
    const { name, version } = JSON.parse(readFileSync(manifest, 'utf8'));
    found.set(`${name}@${version}`, folder);
    installed(join(folder, 'node_modules'), found);
  }
  return found;
}

function npm(filter) {
  const folders = ['.', 'apps/desktop', 'apps/mobile'].reduce(
    (found, app) => installed(join(root, app, 'node_modules'), found),
    new Map(),
  );
  const report = JSON.parse(
    run('pnpm', ['--filter', filter, 'licenses', 'list', '--prod', '--json']),
  );
  return Object.values(report)
    .flat()
    .flatMap(p =>
      p.versions.map(version => ({
        name: p.name,
        version,
        licence: p.license,
        source:
          p.homepage ?? `https://www.npmjs.com/package/${p.name}/v/${version}`,
        folder: folders.get(`${p.name}@${version}`),
      })),
    );
}

const byName = (a, b) =>
  `${a.name} ${a.version}`.localeCompare(`${b.name} ${b.version}`, 'en');

function inventory(only) {
  const groups = [];
  if (only !== 'mobile') {
    groups.push(
      ['Desktop: Rust crates (Linux and Windows)', crates('Cargo.toml', ['--package', 'desktop-app'], ['x86_64-unknown-linux-gnu', 'x86_64-pc-windows-msvc'])],
      ['Desktop: npm packages', npm('desktop-app')],
      ['Extension packages: Rust crates', crates('extensions/Cargo.toml', ['--workspace'], ['wasm32-unknown-unknown'])],
    ); // prettier-ignore
  }
  if (only !== 'desktop')
    groups.push([
      'Android remote: npm packages (includes build tools React Native declares as dependencies)',
      npm('mobile-app'),
    ]);
  return groups.map(([title, packages]) => [title, packages.toSorted(byName)]);
}

/** The licence and notice files a package ships. */
function texts(folder) {
  // An optional package of another platform is not installed here.
  if (!folder) return [];
  return readdirSync(folder)
    .filter(name => /^(licen[cs]e|copying|notice|unlicense)/i.test(name))
    .toSorted()
    .map(name => join(folder, name))
    .filter(path => statSync(path).isFile())
    .map(path => readFileSync(path, 'utf8').replaceAll('\r\n', '\n').trim());
}

function notices(groups) {
  // Many packages ship the same text: print each once, after their names.
  const owners = new Map();
  const without = [];
  for (const [, packages] of groups)
    for (const p of packages) {
      const label = `${p.name} ${p.version} (${p.licence}), ${p.source}`;
      const found = texts(p.folder);
      if (found.length === 0) without.push(label);
      for (const text of found) {
        if (!owners.has(text)) owners.set(text, new Set());
        owners.get(text).add(label);
      }
    }
  const rule = '-'.repeat(72);
  return [
    'Third-party notices of Salokino. Salokino itself is under the GPL-3.0 (LICENSE).',
    'Native libraries and Android libraries are not listed here yet.',
    ...[...owners].map(([text, names]) => `${rule}\n${[...names].join('\n')}\n\n${text}`),
    ...(without.length
      ? [`${rule}\nThese packages ship no licence file; see their source for the text:\n${without.join('\n')}`]
      : []),
    '',
  ].join('\n\n'); // prettier-ignore
}

function markdown(groups) {
  return [
    '# Dependency inventory',
    '',
    'Generated by `node scripts/licences.mjs` from `Cargo.lock`, `extensions/Cargo.lock` and `pnpm-lock.yaml`. Do not edit. What it does not cover is in [Obligations](obligations.md).',
    ...groups.flatMap(([title, packages]) => [
      '',
      `## ${title}`,
      '',
      `${packages.length} packages.`,
      '',
      '| Package | Version | Licence | Source |',
      '| --- | --- | --- | --- |',
      ...packages.map(p => `| ${p.name} | ${p.version} | ${p.licence} | <${p.source}> |`),
    ]),
    '',
  ].join('\n'); // prettier-ignore
}

/** The shared libraries of an extracted AppImage, traced to the Debian
 * packages of the machine that built it (run it there). The licence names are
 * the ones each package declares; they are not checked. */
function nativeLibraries(appdir) {
  const libraries = readdirSync(join(appdir, 'usr/lib'), { recursive: true })
    .map(String)
    .filter(path => /\.so(\.|$)/.test(path))
    .map(path => path.split('/').at(-1));
  const owners = new Map();
  // "package:arch: /path" for every file of that name.
  const matches = run('dpkg', [
    '--search',
    ...libraries.map(name => `*/${name}`),
  ]);
  for (const line of matches
    .split('\n')
    .filter(
      l => l && !l.startsWith('diversion') && !l.startsWith('local diversion'),
    )) {
    const [owner, path] = line.split(': ');
    owners.set(path.split('/').at(-1), owner.split(/[:,]/)[0]);
  }
  const packages = [
    ...new Set(libraries.map(name => owners.get(name)).filter(Boolean)),
  ].toSorted();
  const rows = packages.map(name => {
    const [version, source] = run('dpkg-query', [
      '--show',
      '--showformat',
      '${Version}\t${source:Package}',
      name,
    ]).split('\t');
    const copyright = `/usr/share/doc/${name}/copyright`;
    const declared = existsSync(copyright)
      ? [
          ...new Set(
            readFileSync(copyright, 'utf8').match(/(?<=^License: ).+$/gm) ?? [],
          ),
        ]
      : [];
    return `| ${name} | ${version} | ${source} | ${declared.join(', ').replaceAll('|', '/') || 'see the copyright file'} |`;
  });
  return [
    '# Native libraries of the Linux AppImage',
    '',
    'Generated by `node scripts/licences.mjs --appdir <extracted AppImage>` on the machine that built it. Do not edit. Licence names are copied from each Ubuntu `copyright` file and have not been reviewed; a package often lists licences of files that are not in the library.',
    '',
    `${libraries.length} libraries from ${packages.length} Ubuntu packages.`,
    '',
    '| Package | Version | Source package | Declared licences |',
    '| --- | --- | --- | --- |',
    ...rows,
    '',
    'Not traced to a package:',
    '',
    ...libraries.filter(name => !owners.has(name)).toSorted().map(name => `* ${name}`),
    '',
  ].join('\n'); // prettier-ignore
}

function main() {
  const { values } = parseArgs({
    options: {
      check: { type: 'boolean' },
      notices: { type: 'string' },
      only: { type: 'string' },
      appdir: { type: 'string' },
    },
  });
  if (values.appdir) {
    mkdirSync(join(root, 'docs/legal'), { recursive: true });
    writeFileSync(
      join(root, 'docs/legal/native-linux.md'),
      nativeLibraries(values.appdir),
    );
    return;
  }
  const groups = inventory(values.only);
  const refused = groups.flatMap(([, packages]) =>
    packages.filter(p => !accepted(p.licence)),
  );
  if (refused.length) {
    for (const p of refused)
      console.error(
        `licence not accepted: ${p.name} ${p.version}: ${p.licence}`,
      );
    process.exit(1);
  }
  if (values.notices) {
    mkdirSync(values.notices, { recursive: true });
    writeFileSync(
      join(values.notices, 'THIRD-PARTY-NOTICES.txt'),
      notices(groups),
    );
    copyFileSync(join(root, 'LICENSE'), join(values.notices, 'LICENSE.txt'));
  } else if (!values.check) {
    mkdirSync(join(root, 'docs/legal'), { recursive: true });
    writeFileSync(join(root, 'docs/legal/dependencies.md'), markdown(groups));
  }
  const total = groups.reduce((sum, [, packages]) => sum + packages.length, 0);
  console.log(`${total} packages, all under accepted licences.`);
}

main();
