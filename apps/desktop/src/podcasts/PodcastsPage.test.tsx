import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { podcastSubscribe, podcastUnsubscribe } from '../api/podcasts';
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
  podcastSubscribe: vi.fn(async () => {
    throw 'This address is not an RSS podcast feed.';
  }),
  podcastRefresh: vi.fn(async () => {}),
  podcastUnsubscribe: vi.fn(async () => {}),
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

it('reports a bad feed, plays an episode and removes on confirmation', async () => {
  render(<PodcastsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Subscribe' }));
  expect(
    await screen.findByText('This address is not an RSS podcast feed.'),
  ).toBeTruthy();
  expect(podcastSubscribe).toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: /Show/ }));
  const episode = await screen.findByRole('button', { name: /^Pilot/ });
  expect(episode.textContent).toContain('Explicit');
  fireEvent.click(episode);
  expect(queuePlayItems).toHaveBeenCalledWith('podcast_episode', [8], 0);
  fireEvent.click(screen.getByRole('button', { name: 'Remove subscription' }));
  expect(podcastUnsubscribe).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Confirm removal' }));
  expect(podcastUnsubscribe).toHaveBeenCalledWith(3);
});
