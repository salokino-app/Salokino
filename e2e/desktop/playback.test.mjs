// Play, leave and resume across a restart, choose an audio track, and go to the
// next episode on its own.
import assert from 'node:assert/strict';
import { waitFor } from './driver.mjs';
import { film, library } from './fixtures.mjs';
import { ADMIN_PIN, journey, openFilm, position, setUp } from './journey.mjs';

journey('playback and resume', async ({ media, start, restart }) => {
  library(media);
  // Less than two minutes from the end counts as watched: resume needs more.
  film(media, 'Arrival (2016)', 300);
  let app = await start();
  await setUp(app, media);
  await openFilm(app, 'Arrival');
  await app.press('Play');
  await app.see('/ 5:00');
  await app.key('ArrowRight', 'ArrowRight', 'ArrowRight', ' ');
  await waitFor('the seek', async () => (await position(app)) >= 30);

  // The player is driven by its keys: Enter and Space pause.
  await app.key('t');
  await app.see('French');
  // Where the menu opens depends on what is selected: go down until French.
  await waitFor('the French track', async () => {
    if ((await app.focused()).includes('French')) return true;
    await app.key('ArrowDown');
    return false;
  });
  await app.key('Enter');
  await waitFor(
    'French to be checked',
    async () =>
      (await app.script(
        'return document.activeElement.getAttribute("aria-checked")',
      )) === 'true',
  );
  await app.key('Escape');
  await app.key('Escape');
  await app.see('Resume from');

  app = await restart();
  await app.press(/^Alex/);
  await app.type('PIN', ADMIN_PIN);
  await app.press('Open');
  await openFilm(app, 'Arrival');
  // Resuming goes back a few seconds from where it was left.
  await app.press(/^Resume from 0:[2-4]/);
  await app.see('/ 5:00');
  assert.ok((await position(app)) >= 20);
});

journey('next episode on its own', async ({ media, start }) => {
  library(media);
  const app = await start();
  await setUp(app, media);
  await app.press('Series');
  await app.press(/^The Show/);
  await app.press('Play episode 1');
  await app.see('Next episode in', 40_000);
  await waitFor(
    'episode 2',
    async () => {
      const text = await app.text();
      return text.includes('S01E02') && !text.includes('Next episode in');
    },
    40_000,
  );
  // The tracks of the new file must be listed, not those of the previous one.
  await app.key('t');
  await app.see('English');
});
