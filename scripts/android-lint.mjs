import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '..',
);
const androidDir = path.join(repoRoot, 'apps/mobile/android');
const gradlew = process.platform === 'win32' ? 'gradlew.bat' : './gradlew';

const child = spawn(gradlew, [':app:lintDebug'], {
  cwd: androidDir,
  stdio: 'inherit',
  shell: process.platform === 'win32',
});

child.on('error', error => {
  console.error(error);
  process.exit(1);
});

child.on('exit', code => {
  process.exit(code ?? 1);
});
