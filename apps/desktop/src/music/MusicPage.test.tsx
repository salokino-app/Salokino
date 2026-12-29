import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { favouriteSet } from '../api/lists';
import { musicTracks, type Track } from '../api/music';
import { queueAdd, queuePlayItems } from '../api/queue';
import { MusicPage } from './MusicPage';

vi.mock('../api/music', () => ({
  musicTracks: vi.fn(),
  libraryImage: vi.fn(),
}));
vi.mock('../api/lists', async importOriginal => ({
  ...(await importOriginal<typeof import('../api/lists')>()),
  favouritesList: vi.fn(async () => []),
  favouriteSet: vi.fn(async () => {}),
}));
vi.mock('../api/queue', () => ({
  queueState: vi.fn(async () => null),
  queuePlayItems: vi.fn(async () => {}),
  queueAdd: vi.fn(async () => {}),
  onQueueChanged: vi.fn(async () => () => {}),
  onQueueNotice: vi.fn(async () => () => {}),
}));
vi.mock('../api/player', () => ({
  onPlayerState: vi.fn(async () => () => {}),
  playerSnapshot: vi.fn(async () => []),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));

const track: Track = {
  id: 1,
  path: '/m/a.ogg',
  title: 'Twinkle',
  artist: 'Dcoetzee',
  albumId: 7,
  album: 'Unknown album',
  albumArtist: 'Dcoetzee',
  albumArtistId: 4,
  year: null,
  disc: 1,
  number: 1,
  durationMs: 120000,
  explicit: false,
  coverKey: null,
  available: true,
};

it('browses albums and artists, and Back closes the open one', async () => {
  vi.mocked(musicTracks).mockResolvedValue([track]);
  render(<MusicPage revision={0} />);
  fireEvent.click(await screen.findByRole('button', { name: /Unknown album/ }));
  const row = screen.getByRole('button', { name: /^1 ?Twinkle/ });
  expect(row.textContent).toContain('2:00');
  fireEvent.click(row);
  expect(queuePlayItems).toHaveBeenCalledWith('track', [1], 0);
  fireEvent.click(
    screen.getByRole('button', { name: 'Add Twinkle to the queue' }),
  );
  expect(queueAdd).toHaveBeenCalledWith('track', 1);
  fireEvent.click(
    screen.getByRole('button', { name: 'Add Twinkle to favourites' }),
  );
  expect(favouriteSet).toHaveBeenCalledWith(
    { mediaKind: 'track', mediaId: 1 },
    true,
  );
  expect(
    await screen.findByRole('button', {
      name: 'Remove Twinkle from favourites',
    }),
  ).toBeTruthy();
  fireEvent.keyDown(row, { key: 'Escape' });
  fireEvent.click(screen.getByRole('button', { name: 'Artists' }));
  fireEvent.click(screen.getByRole('button', { name: /Dcoetzee/ }));
  expect(screen.getByRole('heading', { name: 'Dcoetzee' })).toBeTruthy();
});

it('says when there is no music', async () => {
  vi.mocked(musicTracks).mockResolvedValue([]);
  render(<MusicPage revision={0} />);
  expect(await screen.findByText('No music in your library yet.')).toBeTruthy();
});
