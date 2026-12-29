// Scan, recognition and correction, kept over a rescan and a restart. The
// provider answers from recorded responses; the file added later has none.
import assert from 'node:assert/strict';
import { film, library } from './fixtures.mjs';
import {
  addSource,
  ADMIN_PIN,
  createAdmin,
  journey,
  openFilm,
  openSettings,
  pictureShown,
  scanned,
} from './journey.mjs';

journey(
  'scan, recognition and correction',
  async ({ media, start, restart }) => {
    library(media);
    let app = await start();
    await createAdmin(app);
    await openSettings(app);
    await addSource(app, media, 6);
    await app.press('Back');

    await app.press('Films');
    await app.see('Paprika');
    await pictureShown(app, '.artwork');
    await app.press('Series');
    await app.see('The Show');
    await app.press('Music');
    await app.see('Test Tones');
    await pictureShown(app, '.music-cover');

    await openFilm(app, 'Arrival');
    await app.press('Correct information');
    await app.type('Admin PIN', ADMIN_PIN);
    await app.see('File: Arrival (2016).mkv');
    // The wrong title is replaced by one chosen from the provider.
    await app.type('Search title', 'Premier Contact');
    await app.press('Search');
    await app.press(/^Premier Contact/);
    await app.see('Match saved.');
    await app.type('Title', 'Premier Contact, restored');
    await app.press('Save information');
    await app.see('Information saved.');
    await app.see('Typed by an admin');

    film(media, 'Akira (1988)', 5);
    await app.press('Back');
    await openSettings(app);
    await app.press(/^Rescan/);
    await scanned(app, 7);
    await app.press('Back');
    await app.press('Films');
    await app.see('Akira');
    await app.see('Premier Contact, restored');

    app = await restart();
    await app.press(/^Alex/);
    await app.type('PIN', ADMIN_PIN);
    await app.press('Open');
    await app.press('Films');
    await app.see('Premier Contact, restored');
    assert.doesNotMatch(await app.text(), /Arrival/);
  },
);
