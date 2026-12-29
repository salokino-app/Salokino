// A scripted phone pairs, drives playback and the queue, sends a song and is
// revoked. It speaks the same HTTPS API as the Android app.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { waitFor } from './driver.mjs';
import { library, song } from './fixtures.mjs';
import { journey, openSettings, setUp } from './journey.mjs';
import { phone } from './phone.mjs';

/** Opens the pairing window and returns a phone that reads the TV's screen. */
async function pairingWindow(app) {
  await openSettings(app);
  await app.press('Pair a phone');
  await app.see('Code:');
  const code = (
    await app.script(
      "return document.querySelector('.pairing__code strong').textContent",
    )
  ).replace(/\s/g, '');
  return { code, tv: phone(await app.invoke('remote_status')) };
}

const idsByTitle = async tv => {
  const films = (await tv.get('/library/items?media_kind=film')).body.items;
  const tracks = (await tv.get('/library/items?media_kind=track')).body.items;
  return Object.fromEntries(
    [...films, ...tracks].map(item => [item.title, item.media_id]),
  );
};

journey('pairing and control', async ({ media, start }) => {
  library(media);
  const app = await start();
  await setUp(app, media);
  const { code, tv } = await pairingWindow(app);

  assert.equal((await tv.get('/state')).status, 401);
  const wrong = code === '000000' ? '111111' : '000000';
  assert.notEqual((await tv.pair(wrong)).status, 201);
  assert.equal((await tv.pair(code)).status, 201);
  await app.see('Scripted phone is paired.');
  await app.press('Back');

  const ids = await idsByTitle(tv);
  const film = { media_kind: 'film', media_id: ids.Arrival };
  assert.equal((await tv.post('/playback/start', film)).status, 200);
  await app.see('/ 1:30');
  assert.equal((await tv.post('/playback/pause')).status, 200);
  await tv.put('/playback/position', { position_ms: 30_000 });
  await app.see('0:30 / 1:30');
  const { audio_tracks: audio } = (await tv.get('/playback/tracks')).body;
  assert.deepEqual(
    audio.map(track => track.label),
    ['English', 'French'],
  );
  await tv.put('/playback/audio-track', { track_id: audio[1].id });
  await waitFor('the French track', async () => {
    const state = (await tv.get('/state')).body;
    return state.tracks.audio_track_id === audio[1].id;
  });
  assert.equal((await tv.post('/playback/stop')).status, 200);
  await app.gone('/ 1:30');

  // Revoking on the TV cuts the phone off.
  await openSettings(app);
  await app.press('Revoke Scripted phone');
  await app.press('Revoke');
  await app.see('Scripted phone is revoked.');
  assert.equal((await tv.get('/state')).status, 401);
});

journey('queue and send to TV', async ({ media, state, start }) => {
  library(media);
  const app = await start();
  await setUp(app, media);
  const { code, tv } = await pairingWindow(app);
  assert.equal((await tv.pair(code)).status, 201);
  await app.see('Scripted phone is paired.');
  await app.press('Back');

  // The remote plays one track and queues another.
  await app.press('Music');
  await app.press('Tracks');
  await app.press(/First Tone 0?/);
  await app.see('Now playing');
  // The rest of the list is already up next: the track is now there twice.
  await app.press('Add Second Tone to the queue');
  await app.see('Second Tone added to the queue.');
  await waitFor(
    'the queue on the phone',
    async () => (await tv.get('/queue')).body.entries.length === 2,
  );
  await app.press('Next');
  await waitFor('the second track', async () => {
    const now = (await tv.get('/state')).body;
    return now.media?.title === 'Second Tone';
  });

  // The phone edits the queue and the TV follows.
  const ids = await idsByTitle(tv);
  const added = await tv.post('/queue/entries', {
    media_kind: 'track',
    media_id: ids['First Tone'],
  });
  assert.equal(added.status, 201);
  await app.see('Up next');

  const file = song(join(state, 'phone'), 'From The Phone', 3);
  const shared = await tv.upload(
    'from-the-phone.mp3',
    'audio/mpeg',
    readFileSync(file),
  );
  assert.equal(shared.status, 200);
  await waitFor('the shared song', async () => {
    const now = (await tv.get('/state')).body;
    return now.media?.origin === 'upload';
  });

  // Refused: not audio, and an address of the TV itself.
  const text = await tv.upload('a.wav', 'audio/wav', Buffer.from('no'));
  assert.equal(text.status, 415);
  const link = await tv.post('/share/link', {
    url: 'http://127.0.0.1:1/a.mp4',
  });
  assert.ok(link.status >= 400);
});
