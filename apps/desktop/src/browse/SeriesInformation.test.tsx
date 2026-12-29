import { render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { extensionSeriesInfo } from '../api/extensions';
import { SeriesInformation } from './SeriesInformation';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/extensions', () => ({ extensionSeriesInfo: vi.fn() }));

const info = {
  extension: 'a.b',
  title: 'Show',
  summary: 'Provider summary.',
  artworkUrl: null,
  cast: ['A as B'],
  episodeTitle: 'Pilot',
  episodeSummary: null,
  attribution: 'From TVmaze, CC BY-SA 4.0',
  attributionUrl: 'https://www.tvmaze.com/shows/1',
};

it('credits the provider and keeps an existing summary', async () => {
  vi.mocked(extensionSeriesInfo).mockResolvedValue({ info, error: null });
  render(<SeriesInformation path="/a" hasSummary />);
  expect(await screen.findByText(/CC BY-SA 4.0/)).toHaveTextContent(
    'https://www.tvmaze.com/shows/1',
  );
  expect(screen.getByText('Cast: A as B.')).toBeInTheDocument();
  expect(screen.queryByText('Provider summary.')).toBeNull();
});
