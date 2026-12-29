// Install the sleep timer from a local catalogue: refuse, accept, use, disable,
// enable and uninstall. Needs the wasm32-unknown-unknown Rust target.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { createAdmin, journey, openSettings } from './journey.mjs';

const root = join(import.meta.dirname, '../..');

journey('extension lifecycle', async ({ state, start }) => {
  const catalogue = join(state, 'catalogue');
  execFileSync('node', ['scripts/package-extensions.mjs', catalogue], {
    cwd: root,
    stdio: 'pipe',
  });
  const app = await start();
  await createAdmin(app);
  await openSettings(app);
  await app.press('Open a catalogue folder');
  await app.chooseFile(catalogue);

  await app.press('Review and install Sleep timer 1.0.0');
  await app.see('It asks to:');
  await app.press('Cancel');
  assert.deepEqual(await app.invoke('extension_list'), []);
  await app.press('Review and install Sleep timer 1.0.0');
  await app.press('Allow and install');
  await app.see('Sleep timer 1.0.0. Enabled.');

  await app.press('Back');
  await app.press('Home');
  await app.press(/Stop after 15 minutes/);
  await app.see('Playback stops in');

  await openSettings(app);
  await app.press('Disable Sleep timer');
  await app.see('Sleep timer 1.0.0. Disabled.');
  await app.press('Back');
  await app.press('Home');
  await app.see('Your library is empty');
  await app.gone('Sleep timer');

  await openSettings(app);
  await app.press('Enable Sleep timer');
  await app.see('Sleep timer 1.0.0. Enabled.');
  await app.press('Uninstall Sleep timer');
  await app.press('Uninstall');
  await app.see('No extension installed.');
});
