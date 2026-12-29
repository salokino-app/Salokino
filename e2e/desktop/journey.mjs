// What the journeys share: isolated state, the first steps in the app and the
// artifacts kept when one fails.
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { startApp, waitFor } from './driver.mjs';
import { PROVIDER_ENV, recordProvider } from './provider.mjs';

export const ADMIN_PIN = '1234';
const ARTIFACTS = resolve(import.meta.dirname, '../artifacts');

const artifacts = name => join(ARTIFACTS, name.replaceAll(/\W+/g, '-'));

async function keep(name, state, app) {
  const folder = artifacts(name);
  mkdirSync(folder, { recursive: true });
  cpSync(join(state, 'app.log'), join(folder, 'app.log'));
  if (!app) return;
  app.screenshot(join(folder, 'screen.png'));
  writeFileSync(join(folder, 'page.txt'), await app.text().catch(String));
}

/** A journey starts from nothing: its own home folder, media and database. */
export function journey(name, run) {
  test(name, { timeout: 300_000 }, async () => {
    const state = mkdtempSync(join(tmpdir(), 'salokino-e2e-'));
    let app;
    rmSync(artifacts(name), { recursive: true, force: true });
    const start = async () => {
      app = await startApp(state, { env: PROVIDER_ENV });
      return app;
    };
    const context = {
      media: join(state, 'media'),
      state,
      start,
      async restart() {
        await app.close();
        app = undefined;
        return start();
      },
    };
    try {
      await run(context);
    } catch (error) {
      await keep(name, state, app);
      throw error;
    } finally {
      await app?.close();
      rmSync(state, { recursive: true, force: true });
    }
  });
}

/** Creates the first profile, an admin locked by ADMIN_PIN. */
export async function createAdmin(app, name = 'Alex') {
  await app.see('Create the first profile');
  await app.type('Profile name', name);
  await app.type('Admin PIN', ADMIN_PIN);
  await app.type('Repeat the PIN', ADMIN_PIN);
  await app.press('Create profile');
  await app.press('I wrote it down');
  await app.see('Your library is empty');
  recordProvider(app.home);
}

/** Opens the settings with the admin sections shown. */
export async function openSettings(app) {
  await app.press('Settings');
  await app.press('Unlock admin settings');
  await app.type('PIN', ADMIN_PIN);
  await app.press('Unlock');
  await app.see('Sources');
}

/** Waits for every source to be scanned and returns them. */
export function scanned(app, count) {
  return waitFor(
    `a scan of ${count} files`,
    async () => {
      const sources = await app.invoke('library_sources');
      const done = sources.every(source => !source.scanning);
      return (
        done && sources.some(source => source.mediaCount === count) && sources
      );
    },
    60_000,
  );
}

/** Adds `folder` as a source from the settings, with the native chooser. */
export async function addSource(app, folder, count) {
  await app.press('Choose folder');
  await app.chooseFile(folder);
  await app.see(folder);
  await app.press('Add source');
  await scanned(app, count);
}

/** The usual start: an admin with `folder` scanned, on the home screen. */
export async function setUp(app, folder, count = 6) {
  await createAdmin(app);
  await openSettings(app);
  await addSource(app, folder, count);
  await app.press('Back');
  await app.press('Home');
  await app.see('Recently added');
}

/** Opens a film from the films page. */
export async function openFilm(app, name) {
  await app.press('Films');
  await app.press(new RegExp(`^${name}`));
  await app.see('Add to watchlist');
}

/** The time shown by the player, in seconds. */
export async function position(app) {
  const found = (await app.text()).match(/(\d+):(\d\d) \/ \d+:\d\d/);
  return found ? Number(found[1]) * 60 + Number(found[2]) : null;
}

/** Waits for a picture under `selector` to be decoded and displayed. */
export const pictureShown = (app, selector) =>
  waitFor(`a picture in ${selector}`, () =>
    app.script(
      'return [...document.querySelectorAll(arguments[0])].some(i => i.naturalWidth > 0)',
      `${selector} img`,
    ),
  );
