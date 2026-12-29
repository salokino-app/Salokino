import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { queuePlayItems } from '../api/queue';
import { PodcastsPage } from './PodcastsPage';

vi.mock('../api/podcasts', () => ({
  podcastList: vi.fn(async () => [
    {
      id: 3,
      title: 'Show',
      author: 'Host',
      overview: 'About',
      explicit: false,
      coverKey: null,
      lastError: null,
    },
  ]),
  podcastEpisodes: vi.fn(async () => [
    {
      id: 8,
      title: 'Pilot',
      publishedAt: '2026-11-28T10:00:00Z',
      durationMs: 60000,
      explicit: true,
      available: true,
    },
  ]),
}));
vi.mock('../api/queue', () => ({
  queueState: vi.fn(async () => null),
  queuePlayItems: vi.fn(async () => {}),
  onQueueChanged: vi.fn(async () => () => {}),
  onQueueNotice: vi.fn(async () => () => {}),
}));
vi.mock('../api/player', () => ({
  onPlayerState: vi.fn(async () => () => {}),
  playerSnapshot: vi.fn(async () => []),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));

it('plays an episode and leaves subscriptions to Settings', async () => {
  render(<PodcastsPage />);
  fireEvent.click(await screen.findByRole('button', { name: /Show/ }));
  expect(screen.queryByRole('button', { name: /subscri/i })).toBeNull();
  const episode = await screen.findByRole('button', { name: /^Pilot/ });
  expect(episode.textContent).toContain('Explicit');
  fireEvent.click(episode);
  expect(queuePlayItems).toHaveBeenCalledWith('podcast_episode', [8], 0);
});
