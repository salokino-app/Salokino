import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import * as api from '../api/lists';
import { NavScreen } from '../nav/NavScreen';
import { MyList } from './MyList';
import { queuePlayPlaylist } from '../api/queue';

vi.mock('../api/queue', () => ({
  queueState: vi.fn(async () => null),
  queuePlayMedia: vi.fn(async () => {}),
  queuePlayPlaylist: vi.fn(async () => ({ queued: 1, skipped: 1, videos: 2 })),
  onQueueChanged: vi.fn(async () => () => {}),
  onQueueNotice: vi.fn(async () => () => {}),
}));
vi.mock('../api/player', () => ({
  onPlayerState: vi.fn(async () => () => {}),
  playerSnapshot: vi.fn(async () => []),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));

const entry = (entryId: number, title: string): api.PlaylistEntry => ({
  entryId,
  mediaKind: 'film',
  mediaId: entryId,
  status: 'available',
  title,
  path: `/films/${title}.mp4`,
});
let entries: api.PlaylistEntry[];

vi.mock('../api/lists', async importOriginal => ({
  ...(await importOriginal<typeof api>()),
  watchlistList: vi.fn(async () => []),
  favouritesList: vi.fn(async () => [
    {
      mediaKind: 'film',
      mediaId: 9,
      status: 'restricted',
      title: null,
      path: null,
    },
  ]),
  playlistsList: vi.fn(async () => [{ id: 1, name: 'Evening', entries: 2 }]),
  playlistEntries: vi.fn(async () => entries),
  playlistMoveEntry: vi.fn(async () => {
    entries = [entries[1], entries[0]];
  }),
}));

beforeEach(() => {
  entries = [entry(1, 'Sintel'), entry(2, 'Spring')];
});

const setup = () => {
  const onPlay = vi.fn();
  const onBack = vi.fn();
  render(
    <NavScreen name="mylist-test" onBack={onBack}>
      <MyList catalog={[]} onOpen={vi.fn()} onPlay={onPlay} />
    </NavScreen>,
  );
  return { onPlay, onBack };
};

it('shows a restricted favourite without letting it be opened', async () => {
  setup();
  fireEvent.click(screen.getByRole('button', { name: 'Favourites' }));
  const row = await screen.findByRole('button', { name: 'Restricted title' });
  expect(row).toHaveAttribute('aria-disabled', 'true');
  fireEvent.click(row);
  expect(
    screen.getByText('Restricted title: Not available on this profile.'),
  ).toBeInTheDocument();
  expect(screen.getByText('Not available on this profile')).toBeVisible();
});

it('reorders a playlist, plays an entry and goes back to the playlists', async () => {
  const { onPlay, onBack } = setup();
  fireEvent.click(screen.getByRole('button', { name: 'Playlists' }));
  fireEvent.click(
    await screen.findByRole('button', { name: 'Evening, 2 entries' }),
  );
  fireEvent.click(
    await screen.findByRole('button', { name: 'Move Sintel down' }),
  );
  expect(
    await screen.findByText('Sintel moved to position 2 of 2.'),
  ).toBeInTheDocument();
  expect(api.playlistMoveEntry).toHaveBeenCalledWith(1, 1, 1);
  await waitFor(() =>
    expect(
      screen.getByRole('button', { name: 'Move Sintel down' }),
    ).toHaveFocus(),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Spring' }));
  expect(onPlay).toHaveBeenCalledWith({
    path: '/films/Spring.mp4',
    title: 'Spring',
  });
  fireEvent.keyDown(document.activeElement!, { key: 'Escape' });
  expect(
    await screen.findByRole('button', { name: 'New playlist' }),
  ).toBeInTheDocument();
  expect(onBack).not.toHaveBeenCalled();
});

it('plays a playlist through the queue and says what was left out', async () => {
  setup();
  fireEvent.click(screen.getByRole('button', { name: 'Playlists' }));
  fireEvent.click(
    await screen.findByRole('button', { name: 'Evening, 2 entries' }),
  );
  fireEvent.click(
    screen.getByRole('button', { name: 'Play music and podcasts' }),
  );
  expect(
    await screen.findByText(
      'Playing 1 entry. 1 skipped: missing, restricted or unavailable. 2 videos not added to the queue.',
    ),
  ).toBeInTheDocument();
  expect(queuePlayPlaylist).toHaveBeenCalledWith(1);
});
