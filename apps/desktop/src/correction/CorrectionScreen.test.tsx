import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import * as api from '../api/correction';
import { CorrectionScreen } from './CorrectionScreen';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/auth', () => ({
  authStatus: vi.fn(async () => ({ signedIn: true, hasPin: true })),
  authSignIn: vi.fn(),
  authSignOut: vi.fn(async () => {}),
}));
vi.mock('../api/correction', () => ({
  correctionGet: vi.fn(),
  correctionSearch: vi.fn(async () => []),
  correctionChoose: vi.fn(async () => {}),
  correctionSave: vi.fn(async () => {}),
  correctionReset: vi.fn(),
}));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.correctionGet).mockResolvedValue({
    fileName: 'Big.Buck.Bunny.2008.1080p.mp4',
    title: null,
    year: null,
    summary: null,
    ageRating: null,
    certification: null,
    certificationRegion: null,
    provenance: null,
    edited: [],
    corrected: false,
    searchTitle: 'Big Buck Bunny',
    season: null,
    episode: null,
    canSearch: true,
  });
});

const press = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole('button', { name }));

it('announces an empty search, then saves the chosen candidate', async () => {
  render(<CorrectionScreen fileId={4} onBack={vi.fn()} />);
  expect(await screen.findByText('Not recognised')).toBeVisible();
  press('Search');
  expect(
    await screen.findByText('No result. Try another title.'),
  ).toBeInTheDocument();

  vi.mocked(api.correctionSearch).mockResolvedValue([
    { tmdbId: 1, title: 'Big Buck Bunny', year: 2008, overview: null },
    { tmdbId: 2, title: 'Big Buck Bunny', year: 2014, overview: null },
  ]);
  press('Search');
  fireEvent.click(
    await screen.findByRole('button', { name: 'Big Buck Bunny (2014)' }),
  );
  expect(await screen.findByText('Match saved.')).toBeInTheDocument();
  expect(api.correctionChoose).toHaveBeenCalledWith(4, 2, null);
});

it('saves typed information with an age rating', async () => {
  render(<CorrectionScreen fileId={4} onBack={vi.fn()} />);
  await screen.findByText('Not recognised');
  press('12+');
  press('Save information');
  expect(await screen.findByText('Information saved.')).toBeInTheDocument();
  expect(api.correctionSave).toHaveBeenCalledWith(4, {
    title: 'Big Buck Bunny',
    year: null,
    summary: null,
    ageRating: 12,
  });
});
