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
import darkTheme from '../../../themes/dark.json';
import lightTheme from '../../../themes/light.json';
import {
  libraryAccessibility,
  librarySetAccessibility,
} from './api/accessibility';
import { librarySetTheme, libraryTheme, type Theme } from './api/theme';
import { libraryBrowse, type BrowseItem } from './api/browse';
import { downloadOfflineVideos } from './api/downloads';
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
const watchListeners = new Set<() => void>();
const emitWatch = () => watchListeners.forEach(listener => listener());
vi.mock('./api/watch', () => ({
  watchState: vi.fn(),
  setAutoplay: vi.fn(async () => {}),
  onWatchChanged: vi.fn(async (refresh: () => void) => {
    watchListeners.add(refresh);
    return () => {
      watchListeners.delete(refresh);
    };
  }),
}));
vi.mock('./api/accessibility', () => ({
  libraryAccessibility: vi.fn(),
  librarySetAccessibility: vi.fn(),
}));
vi.mock('./api/theme', () => ({
  libraryTheme: vi.fn(),
  librarySetTheme: vi.fn(),
}));
vi.mock('./api/extensions', () => ({
  extensionWidgets: vi.fn(async () => []),
  extensionSources: vi.fn(async () => []),
  extensionSeriesInfo: vi.fn(async () => ({ info: null, error: null })),
  onExtensionsChanged: vi.fn(async () => () => {}),
  onWidgetsChanged: vi.fn(async () => () => {}),
}));
let downloadsChanged: () => void = () => {};
vi.mock('./api/downloads', () => ({
  downloadOfflineVideos: vi.fn(async () => []),
  onDownloads: vi.fn(async (refresh: () => void) => {
    downloadsChanged = refresh;
    return () => {};
  }),
  onShare: () => false,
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
const dark = darkTheme as Theme;
const light = lightTheme as Theme;
const themed = (
  theme: Theme,
  preference: string | null = null,
  warning: string | null = null,
) => ({
  preference,
  theme,
  themes: [dark, light].map(({ id, name }) => ({ id, name })),
  defaultId: 'dark',
  warning,
});

beforeEach(() => {
  forgetFocus();
  vi.clearAllMocks();
  vi.mocked(watchState).mockResolvedValue(none);
  vi.mocked(libraryTheme).mockResolvedValue(themed(dark));
  vi.mocked(libraryAccessibility).mockResolvedValue({
    textScale: 100,
    reduceMotion: false,
  });
  vi.mocked(librarySetAccessibility).mockImplementation(async value => value);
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

const filmTiles = () =>
  within(screen.getByRole('region', { name: 'Films' }))
    .queryAllByRole('button')
    .map(b => b.textContent);

it('lists the downloaded titles and follows downloads', async () => {
  const other = { ...film, id: 9, title: 'Sicario', path: 'smb://nas/s.mkv' };
  vi.mocked(libraryBrowse).mockResolvedValue([film, other]);
  render(<App />);
  activate(button('Films'));
  activate(await screen.findByRole('button', { name: 'Show: All' }));
  activate(
    within(screen.getByRole('dialog', { name: 'Show' })).getByRole('button', {
      name: 'Downloaded',
    }),
  );
  await waitFor(() => expect(filmTiles()).toEqual([]));
  vi.mocked(downloadOfflineVideos).mockResolvedValue([other.path]);
  await act(async () => downloadsChanged());
  expect(filmTiles()).toEqual(['SSicario']);
  vi.mocked(downloadOfflineVideos).mockResolvedValue([]);
  await act(async () => downloadsChanged());
  expect(filmTiles()).toEqual([]);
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

it('switches the theme live, keeps the focus and changes the home layout', async () => {
  vi.mocked(librarySetTheme).mockResolvedValue(themed(light, 'light'));
  render(<App />);
  await screen.findByRole('region', { name: 'Recently added' });
  const main = screen.getByRole('application');
  expect(main).not.toHaveClass('browse-app--side');
  activate(button('Settings'));
  const choice = await screen.findByRole('button', { name: 'Salokino Light' });
  activate(choice);
  await waitFor(() => expect(choice).toHaveAttribute('aria-pressed', 'true'));
  expect(choice).toHaveFocus();
  expect(librarySetTheme).toHaveBeenCalledWith('light');
  expect(main).toHaveClass('browse-app--side');
  expect(
    document.documentElement.style.getPropertyValue('--color-background'),
  ).toBe('#FFFFFF');
  back();
  expect(button('Settings')).toHaveFocus();
  expect(
    await screen.findByRole('heading', { name: 'Home' }),
  ).toBeInTheDocument();
  expect(
    screen
      .getByRole('region', { name: 'Recently added' })
      .querySelector('.poster-grid'),
  ).not.toBeNull();
});

it('keeps the focused title when a profile switch changes the layout', async () => {
  render(<App />);
  const shelf = await screen.findByRole('region', { name: 'Recently added' });
  const tile = within(shelf).getByRole('button', { name: 'Arrival' });
  act(() => tile.focus());
  vi.mocked(libraryTheme).mockResolvedValue(themed(light, 'light'));
  await act(async () => emitWatch());
  expect(screen.getByRole('application')).toHaveClass('browse-app--side');
  expect(tile).toHaveFocus();
});

it('does not remount the player when the theme changes', async () => {
  render(<App />);
  const shelf = await screen.findByRole('region', { name: 'Recently added' });
  vi.mocked(watchState).mockResolvedValue(
    withWatch([saved('/disk/movie.mkv', 65_000)]),
  );
  await act(async () => emitWatch());
  activate(
    within(screen.getByRole('region', { name: 'Continue watching' })).getByRole(
      'button',
    ),
  );
  const player = button('Playing /disk/movie.mkv resumed');
  act(() => player.focus());
  vi.mocked(libraryTheme).mockResolvedValue(themed(light, 'light'));
  await act(async () => emitWatch());
  expect(button('Playing /disk/movie.mkv resumed')).toBe(player);
  expect(player).toHaveFocus();
  expect(shelf).not.toBeInTheDocument();
});

it('explains a fallback to the default theme', async () => {
  vi.mocked(libraryTheme).mockResolvedValue(
    themed(dark, 'gone', 'The theme "gone" is not available.'),
  );
  render(<App />);
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'The theme "gone" is not available.',
  );
});

it.each([dark, light])(
  'applies the text size and reduced motion under $id and keeps the focus',
  async theme => {
    vi.mocked(libraryTheme).mockResolvedValue(themed(theme));
    render(<App />);
    activate(button('Settings'));
    const size = await screen.findByRole('button', { name: 'Text 150 %' });
    activate(size);
    await waitFor(() => expect(size).toHaveAttribute('aria-pressed', 'true'));
    expect(size).toHaveFocus();
    const root = document.documentElement;
    expect(root.style.getPropertyValue('--text-scale')).toBe('1.5');
    activate(button('Reduce motion · Off'));
    await waitFor(() => expect(root).toHaveAttribute('data-reduce-motion'));
    expect(button('Reduce motion · On')).toHaveFocus();
    expect(librarySetAccessibility).toHaveBeenLastCalledWith({
      textScale: 150,
      reduceMotion: true,
    });
  },
);
