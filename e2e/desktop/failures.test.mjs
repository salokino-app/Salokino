// A source folder that disappears and comes back, a share nobody answers for
// and a podcast feed that goes down.
import { renameSync } from 'node:fs';
import { createServer } from 'node:http';
import { library } from './fixtures.mjs';
import { journey, openSettings, setUp } from './journey.mjs';

const FEED = `<?xml version="1.0"?><rss version="2.0"><channel>
<title>Fixture Cast</title><item><title>Episode one</title><guid>1</guid>
<enclosure url="http://127.0.0.1:9/1.mp3" type="audio/mpeg" length="1"/></item>
</channel></rss>`;

journey('source and provider failures', async ({ media, start }) => {
  library(media);
  const app = await start();
  await setUp(app, media);

  // The disk is unplugged, then plugged back.
  renameSync(media, media + '-unplugged');
  await openSettings(app);
  await app.press(/^Rescan/);
  await app.press('Back');
  await app.press('Films');
  await app.press('Retry media', { timeout: 40_000 });
  await app.see('Arrival');
  renameSync(media + '-unplugged', media);
  await app.press('Retry media');
  await app.see('media is back online.');
  await app.gone('⚠');

  await openSettings(app);
  await app.see('system keychain');
  // Without a system keychain, passwords go to a vault.
  if ((await app.text()).includes('Create vault')) {
    await app.press('Create vault');
    await app.type('Vault password', 'fixture password');
    await app.type('Repeat the password', 'fixture password');
    await app.press('Create');
    await app.see('Vault created and unlocked.');
  }
  await app.type('Share source name', 'Attic');
  await app.type('Server', '127.0.0.1:1');
  await app.type('Share', 'films');
  await app.type('User name', 'fixture');
  await app.type('Password', 'fixture');
  await app.press('Add share');
  await app.see('The server is unreachable', 40_000);
  await app.see('Source offline');

  let up = true;
  const provider = createServer((request, response) => {
    response.writeHead(up ? 200 : 503, {
      'content-type': 'application/rss+xml',
    });
    response.end(up ? FEED : '');
  });
  await new Promise(done => provider.listen(0, '127.0.0.1', done));
  try {
    const { port } = provider.address();
    await app.type('Feed address', `http://127.0.0.1:${port}/feed.xml`);
    await app.press('Subscribe');
    await app.see('Fixture Cast');
    up = false;
    await app.press('Refresh Fixture Cast');
    await app.see('503');
    up = true;
    await app.press('Refresh Fixture Cast');
    await app.see('Fixture Cast: episodes updated.');
  } finally {
    provider.close();
  }
});
