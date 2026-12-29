import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { podcastSubscribe, podcastUnsubscribe } from '../api/podcasts';
import { PodcastsSettings } from './PodcastsSettings';

vi.mock('../api/podcasts', () => ({
  podcastList: vi.fn(async () => [{ id: 3, title: 'Show' }]),
  podcastSubscribe: vi.fn(async () => {
    throw 'This address is not an RSS podcast feed.';
  }),
  podcastRefresh: vi.fn(async () => {}),
  podcastUnsubscribe: vi.fn(async () => {}),
}));

it('reports a bad feed and removes a subscription after confirmation', async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
  render(<PodcastsSettings />);
  fireEvent.click(await screen.findByRole('button', { name: 'Subscribe' }));
  expect(
    await screen.findByText('This address is not an RSS podcast feed.'),
  ).toBeTruthy();
  expect(podcastSubscribe).toHaveBeenCalled();
  fireEvent.click(
    await screen.findByRole('button', {
      name: 'Remove the subscription to Show',
    }),
  );
  expect(podcastUnsubscribe).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Remove' }));
  expect(podcastUnsubscribe).toHaveBeenCalledWith(3);
});
