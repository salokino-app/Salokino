// A kids profile only sees what its age level allows, keeps its own watchlist
// and cannot be left without the parental PIN, before and after a restart.
import assert from 'node:assert/strict';
import { library } from './fixtures.mjs';
import {
  ADMIN_PIN,
  journey,
  openFilm,
  openSettings,
  setUp,
} from './journey.mjs';

const PARENTAL_PIN = '9999';

async function leaveKid(app, parental) {
  await app.press(/Switch profile$/);
  await app.press(/^Alex/);
  await app.type('Parental PIN', parental);
  await app.type('PIN', ADMIN_PIN);
  await app.press('Open');
}

/** The watchlist, read once `loaded` shows: it is fetched after the page. */
async function myList(app, loaded) {
  await app.press('My list');
  await app.see(loaded);
  return app.text();
}

journey('profile restrictions', async ({ media, start, restart }) => {
  library(media);
  let app = await start();
  await setUp(app, media);

  // Paprika is rated R and Arrival G. The admin keeps Paprika for later.
  await openFilm(app, 'Paprika');
  await app.press('Add to watchlist');
  await app.see('Remove from watchlist');
  await app.press('Back');

  await openSettings(app);
  await app.press('Add profile');
  await app.type('Profile name', 'Kid');
  await app.press('Add');
  await app.press('Kids rules of Kid');
  await app.type('Parental PIN', PARENTAL_PIN);
  await app.type('Repeat the parental PIN', PARENTAL_PIN);
  await app.press('Save');
  await app.see('kids: up to');
  await app.press('Back');

  await app.press(/Switch profile$/);
  await app.press(/^Kid/);
  await app.press('Films');
  await app.see('Arrival');
  assert.doesNotMatch(await app.text(), /Paprika/);
  assert.doesNotMatch(await myList(app, 'Watchlist is empty.'), /Paprika/);
  await openFilm(app, 'Arrival');
  await app.press('Add to watchlist');
  await app.see('Remove from watchlist');
  await app.press('Back');
  // Rust refuses, whatever the screen offers.
  await assert.rejects(
    app.invoke('library_add_source', { name: 'x', path: media, region: 'US' }),
  );

  await leaveKid(app, '0000');
  await app.see('PIN', 5000);
  await app.press('Cancel');
  app = await restart();
  await app.see("Who's watching?");
  await app.press(/^Alex/);
  await app.type('Parental PIN', PARENTAL_PIN);
  await app.type('PIN', ADMIN_PIN);
  await app.press('Open');
  const admin = await myList(app, 'Paprika');
  assert.doesNotMatch(admin, /Arrival/);
});
