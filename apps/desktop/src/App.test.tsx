import { musicTracks, type Track } from './api/music';
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import App from './App';
import { libraryBrowse, type BrowseItem } from './api/browse';
import { watchState, type Progress, type WatchState } from './api/watch';
import { forgetFocus } from './nav/focus';

vi.mock('./api/browse', () => ({
  libraryBrowse: vi.fn(),
  onRecognition: vi.fn(async () => () => {}),
  cachedPoster: vi.fn(),
}));
vi.mock('./api/player', () => ({
  onPlayerState: vi.fn(() => Promise.resolve(() => {})),
  playerSnapshot: vi.fn(() => Promise.resolve([])),
}));
let emitWatch: () => void = () => {};
vi.mock('./api/watch', () => ({
  watchState: vi.fn(),
  setAutoplay: vi.fn(async () => {}),
  onWatchChanged: vi.fn(async (refresh: () => void) => {
    emitWatch = refresh;
    return () => {};
  }),
}));
vi.mock('./api/library', () => ({
  librarySources: vi.fn(async () => []),
  onLibraryScan: vi.fn(async () => () => {}),
}));
vi.mock('./api/app', () => ({
  getAppInfo: vi.fn(async () => ({ name: 'Salokino' })),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('./player/PlayerScreen', () => ({
  PlayerScreen: ({
    path,
    fromStart,
    onBack,
  }: {
    path: string;
    fromStart?: boolean;
    onBack: () => void;
  }) => (
    <button onClick={() => onBack()}>
      Playing {path} {fromStart ? 'from start' : 'resumed'}
    </button>
  ),
}));

const film: BrowseItem = {
  id: 1,
  title: 'Arrival',
  source: 'Disk',
  sourceId: 1,
  path: '/disk/movie.mkv',
  year: 2016,
  genres: ['Drama'],
  summary: 'First contact.',
  posterPath: null,
  seriesId: null,
  series: null,
  seriesSummary: null,
  season: null,
  episode: null,
};
const episodes = [1, 2].map(n => ({
  ...film,
  id: n + 1,
  path: '/disk/episode-' + n,
  title: 'Atlas S0' + n + 'E01',
  series: 'Atlas',
  seriesId: 'tv/5',
  seriesSummary: 'An expedition.',
  season: n,
  episode: 1,
}));
const catalog = [film, ...episodes];

const none: WatchState = {
  profileId: 1,
  autoplay: true,
  progress: [],
  continueWatching: [],
};
const saved = (
  path: string,
  positionMs: number,
  finished = false,
): Progress => ({ path, positionMs, finished, available: true });
const withWatch = (
  progress: Progress[],
  continueWatching = progress.filter(p => !p.finished),
): WatchState => ({
  ...none,
  progress,
  continueWatching: continueWatching.map(({ path, available }) => ({
    path,
    available,
  })),
});

vi.mock('./api/music', () => ({
  musicTracks: vi.fn(async () => []),
  libraryImage: vi.fn(),
}));
vi.mock('./api/podcasts', () => ({ podcastList: vi.fn(async () => []) }));

beforeEach(() => {
  forgetFocus();
  vi.clearAllMocks();
  vi.mocked(watchState).mockResolvedValue(none);
  vi.mocked(libraryBrowse).mockImplementation(async query =>
    catalog.filter(
      item =>
        item.title.toLowerCase().includes(query.text?.toLowerCase() ?? '') &&
        (!query.genre || item.genres.includes(query.genre)) &&
        (!query.year || query.year === item.year),
    ),
  );
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

function activate(button: HTMLElement) {
  act(() => button.focus());
  fireEvent.click(button); // Native buttons dispatch click on Enter.
}
function back() {
  fireEvent.keyDown(document.activeElement ?? window, { key: 'Escape' });
}
const button = (name: string) => screen.getByRole('button', { name });

it('does not call a music-only library empty', async () => {
  vi.mocked(libraryBrowse).mockResolvedValue([]);
  vi.mocked(musicTracks).mockResolvedValueOnce([{} as Track]);
  render(<App />);
  expect(
    await screen.findByRole('heading', { name: 'No films or series yet' }),
  ).toBeVisible();
  expect(screen.queryByText('Your library is empty')).toBeNull();
});

it('opens Sources from an empty Home and restores the opener on Back', async () => {
  vi.mocked(libraryBrowse).mockResolvedValue([]);
  render(<App />);
  expect(
    await screen.findByRole('heading', { name: 'Your library is empty' }),
  ).toBeVisible();
  activate(button('Settings'));
  expect(screen.getByRole('heading', { name: 'Settings' })).toHaveFocus();
  back();
  expect(button('Settings')).toHaveFocus();
});

it('keeps the filtered grid, play button and library selection on return', async () => {
  render(<App />);
  activate(button('Films'));
  await screen.findByRole('region', { name: 'Films' });
  activate(button('Genre: All'));
  activate(
    within(screen.getByRole('dialog', { name: 'Genre' })).getByRole('button', {
      name: 'Drama',
    }),
  );
  const tile = await screen.findByRole('button', { name: 'Arrival' });
  expect(libraryBrowse).toHaveBeenCalledWith(
    expect.objectContaining({ genre: 'Drama' }),
  );
  activate(tile);
  activate(button('Play'));
  activate(button('Playing /disk/movie.mkv resumed'));
  expect(button('Play')).toHaveFocus();
  back();
  expect(button('Arrival')).toHaveFocus();
  back();
  expect(button('Sort: Recently added')).toHaveFocus();
});

it('lists Continue watching from the saved watch state and resumes from Home', async () => {
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 65_000)]),
  );
  render(<App />);
  const shelf = await screen.findByRole('region', {
    name: 'Continue watching',
  });
  const tile = await within(shelf).findByRole('button', {
    name: 'Arrival Resume',
  });
  activate(tile);
  activate(button('Playing /disk/movie.mkv resumed'));
  expect(
    within(screen.getByRole('region', { name: 'Continue watching' })).getByRole(
      'button',
    ),
  ).toHaveFocus();
});

it('keeps finished videos out of Continue watching and refreshes on watch-changed', async () => {
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 90_000, true)]),
  );
  render(<App />);
  const shelf = await screen.findByRole('region', {
    name: 'Continue watching',
  });
  expect(
    await within(screen.getByRole('region', { name: 'Films' })).findByRole(
      'button',
      { name: 'Arrival Watched' },
    ),
  ).toBeVisible();
  expect(within(shelf).getByText('No videos in progress.')).toBeVisible();
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 30_000)]),
  );
  act(() => emitWatch());
  expect(
    await within(shelf).findByRole('button', { name: 'Arrival Resume' }),
  ).toBeVisible();
});

it('offers Resume from and Play from start on a film detail page', async () => {
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 65_000)]),
  );
  render(<App />);
  activate(
    await within(
      await screen.findByRole('region', { name: 'Recently added' }),
    ).findByRole('button', { name: 'Arrival Resume' }),
  );
  activate(await screen.findByRole('button', { name: 'Play from start' }));
  activate(button('Playing /disk/movie.mkv from start'));
  expect(button('Play from start')).toHaveFocus();
  activate(button('Resume from 1:00'));
  activate(button('Playing /disk/movie.mkv resumed'));
});

it('resumes the latest episode of a series from its detail page', async () => {
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/episode-2', 125_000)]),
  );
  render(<App />);
  activate(button('Series'));
  activate(await screen.findByRole('button', { name: 'Atlas Resume' }));
  expect(button('Resume episode 1 from 2:00')).toBeVisible();
  activate(button('Play episode 1 from start'));
  activate(button('Playing /disk/episode-2 from start'));
});

it('filters the Films page by watched and unwatched', async () => {
  const other = { ...film, id: 9, title: 'Sicario', path: '/disk/other.mkv' };
  vi.mocked(libraryBrowse).mockResolvedValue([film, other]);
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 90_000, true)]),
  );
  render(<App />);
  activate(button('Films'));
  await within(await screen.findByRole('region', { name: 'Films' })).findByRole(
    'button',
    { name: 'Arrival Watched' },
  );
  activate(button('Show: All'));
  activate(
    within(screen.getByRole('dialog', { name: 'Show' })).getByRole('button', {
      name: 'Watched',
    }),
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole('region', { name: 'Films' }))
        .getAllByRole('button')
        .map(b => b.textContent),
    ).toEqual(['AArrivalWatched']),
  );
  activate(button('Show: Watched'));
  activate(
    within(screen.getByRole('dialog', { name: 'Show' })).getByRole('button', {
      name: 'Unwatched',
    }),
  );
  await waitFor(() =>
    expect(
      within(screen.getByRole('region', { name: 'Films' }))
        .getAllByRole('button')
        .map(b => b.textContent),
    ).toEqual(['SSicario']),
  );
});

it('searches on the TV keyboard and restores the selected season, episode and search result', async () => {
  render(<App />);
  activate(button('Search'));
  const field = screen.getByRole('searchbox');
  expect(field).toHaveFocus();
  expect(screen.getByText('Press Enter to type')).toBeVisible();
  fireEvent.keyDown(field, { key: 'Enter' });
  activate(button('a'));
  activate(button('t'));
  expect(field).toHaveValue('at');
  const tile = await screen.findByRole('button', { name: 'Atlas' });
  act(() => button('j').focus());
  fireEvent.keyDown(document.activeElement!, { key: 'ArrowRight' });
  expect(tile).toHaveFocus();
  activate(tile);
  activate(button('Season 2'));
  expect(button('Atlas S02E01 First contact.')).toHaveFocus();
  activate(button('Atlas S02E01 First contact.'));
  activate(button('Playing /disk/episode-2 resumed'));
  expect(button('Atlas S02E01 First contact.')).toHaveFocus();
  back();
  expect(button('Season 2')).toHaveFocus();
  back();
  expect(button('Play episode 1')).toHaveFocus();
  back();
  expect(button('Atlas')).toHaveFocus();
  expect(screen.getByRole('searchbox')).toHaveValue('at');
});
