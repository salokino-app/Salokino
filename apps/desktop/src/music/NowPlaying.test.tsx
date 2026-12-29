import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { queueMove, queueRemove, queueSetRepeat } from '../api/queue';
import { NowPlaying } from './NowPlaying';

const entry = (n: number, title: string) => ({
  entryId: 'entry_' + n,
  mediaKind: 'track',
  mediaId: n,
  title,
  subtitle: 'Singer',
  available: true,
});

vi.mock('../api/queue', () => ({
  queueState: vi.fn(async () => ({
    current: entry(1, 'First'),
    entries: [entry(2, 'Second'), entry(3, 'Third')],
    shuffle: false,
    repeat: 'off',
  })),
  queueMove: vi.fn(async () => {}),
  queueRemove: vi.fn(async () => {}),
  queueSetRepeat: vi.fn(async () => {}),
  onQueueChanged: vi.fn(async () => () => {}),
  onQueueNotice: vi.fn(async () => () => {}),
}));
vi.mock('../api/player', () => ({
  onPlayerState: vi.fn(async () => () => {}),
  playerSnapshot: vi.fn(async () => []),
}));
vi.mock('../api/music', () => ({ musicLyrics: vi.fn(async () => null) }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));

it('shows the current item and edits the upcoming entries', async () => {
  render(<NowPlaying />);
  await screen.findByRole('heading', { name: 'First' });
  fireEvent.click(screen.getByRole('button', { name: 'Move Third up' }));
  expect(queueMove).toHaveBeenCalledWith('entry_3', 0);
  fireEvent.click(
    screen.getByRole('button', { name: 'Remove Second from the queue' }),
  );
  expect(queueRemove).toHaveBeenCalledWith('entry_2');
  fireEvent.click(screen.getByRole('button', { name: 'Repeat: off' }));
  expect(queueSetRepeat).toHaveBeenCalledWith('all');
});
