import { useCallback, useEffect, useMemo, useState } from 'react';
import { Announcer } from './Announcer';
import { getAppInfo } from './api/app';
import { onPlayerState, playerSnapshot } from './api/player';
import { STATE_LABEL } from './api/health';
import { onRecognition, type BrowseItem, type BrowseQuery } from './api/browse';
import { onLibraryScan } from './api/library';
import { Detail } from './browse/Detail';
import { FilterBar, type Filters } from './browse/Filters';
import { Artwork, seriesTiles, Tiles, type TileStatus } from './browse/Tiles';
import { SourceAlerts } from './browse/SourceAlerts';
import { useBrowse } from './browse/useBrowse';
import { useDownloaded } from './browse/useDownloaded';
import { Sources } from './browse/Sources';
import { Widgets } from './browse/Widgets';
import { onExtensionsChanged } from './api/extensions';
import { useSourceStates } from './browse/useSourceStates';
import { useWatch } from './browse/useWatch';
import { TextField } from './input/TextField';
import { MusicPage } from './music/MusicPage';
import { MusicResults } from './music/MusicResults';
import { EmptyHome } from './browse/EmptyHome';
import { PodcastsPage } from './podcasts/PodcastsPage';
import { NavScreen } from './nav/NavScreen';
import { focusElement } from './nav/focus';
import { MyList } from './lists/MyList';
import { DownloadsPage } from './downloads/DownloadsPage';
import { CorrectionScreen } from './correction/CorrectionScreen';
import { titleFromPath } from './player/format';
import { PlayerScreen } from './player/PlayerScreen';
import { SettingsScreen } from './settings/SettingsScreen';
import type { Profile } from './api/profiles';
import { useAccessibility } from './theme/useAccessibility';
import { useTheme } from './theme/useTheme';
import './browse/browse.css';

const tabs = [
  'Home',
  'Films',
  'Series',
  'Music',
  'Podcasts',
  'My list',
  'Downloads',
  'Search',
] as const;
type Page = (typeof tabs)[number] | 'Extensions';
const recent: BrowseQuery = { sort: 'recent' };
const defaults: Filters = {};

function focus(selector: string) {
  const element = document.querySelector<HTMLElement>(selector);
  if (element) focusElement(element);
}

function App({
  profile,
  onSwitchProfile,
}: {
  profile?: Profile;
  onSwitchProfile?: () => void;
}) {
  const [page, setPage] = useState<Page>('Home');
  const [settings, setSettings] = useState(false);
  const [detail, setDetail] = useState<BrowseItem | null>(null);
  const [season, setSeason] = useState<number | null>(null);
  const [correcting, setCorrecting] = useState<number | null>(null);
  const [playing, setPlaying] = useState<{
    path: string;
    title: string;
    fromStart?: boolean;
    attached?: boolean;
    source?: { extension: string; item: string };
  } | null>(null);
  const [notice, setNotice] = useState('');
  const watch = useWatch();
  const appearance = useTheme();
  const accessibility = useAccessibility();
  const layout = appearance.view?.theme?.layout;
  const gridHome = layout?.home === 'grid';
  const sources = useSourceStates();
  const [previewId, setPreviewId] = useState<number>();
  const [text, setText] = useState('');
  const [filters, setFilters] = useState<Partial<Record<Page, Filters>>>({});
  const [revision, setRevision] = useState(0);
  const refresh = useCallback(() => setRevision(n => n + 1), []);
  const downloaded = useDownloaded();
  const closePlayer = useCallback((message = '') => {
    setNotice(message);
    setPlaying(null);
  }, []);
  useEffect(() => {
    getAppInfo()
      .then(info => {
        document.title = info.name;
      })
      .catch(console.error);
    const subscriptions = [
      onLibraryScan(event => {
        if (event.state === 'done') refresh();
      }),
      onRecognition(refresh),
      // A sentence when the host stopped an extension.
      onExtensionsChanged(message => {
        if (message) setNotice(message);
      }),
    ];
    return () => {
      subscriptions.forEach(sub => {
        void sub.then(stop => stop()).catch(() => {});
      });
    };
  }, [refresh]);

  // A load from another controller (or the launch fixture) already owns a Rust session.
  useEffect(() => {
    let mounted = true;
    let changes = 0;
    const attach = (path: string) => {
      if (mounted)
        setPlaying(
          current =>
            current ?? { path, title: titleFromPath(path), attached: true },
        );
    };
    const listener = onPlayerState(state => {
      if (state.name === 'playing-item') {
        changes++;
        attach(state.value);
      } else if (
        state.name === 'returned' ||
        (state.name === 'idle' && state.value)
      ) {
        changes++;
      }
    });
    void listener
      .then(async () => {
        const request = changes;
        const snapshot = await playerSnapshot();
        if (request === changes) {
          const item = snapshot.find(state => state.name === 'playing-item');
          if (item?.name === 'playing-item') attach(item.value);
        }
      })
      .catch(() => {});
    return () => {
      mounted = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, []);

  const library = page === 'Films' || page === 'Series';
  const filter = filters[page] ?? defaults;
  const query = useMemo((): BrowseQuery | null => {
    if (page === 'Search' && text.trim()) return { text, sort: 'title' };
    if (library)
      return {
        genre: filter.genre,
        year: filter.year,
        sourceId: filter.sourceId,
        sort: filter.sort,
      };
    return null;
  }, [page, library, filter, text]);
  const catalog = useBrowse(recent, revision);
  const matches = useBrowse(query, revision);
  const items = catalog?.items ?? [];
  const paths = new Map(items.map(item => [item.path, item]));
  const progress = new Map(
    (watch.state?.progress ?? []).map(entry => [entry.path, entry]),
  );
  const recentPaths = (watch.state?.continueWatching ?? []).map(
    entry => entry.path,
  );
  const continuing = (watch.state?.continueWatching ?? []).flatMap(entry => {
    const item = paths.get(entry.path);
    return item ? [item] : [];
  });
  /** Resume or Watched label of a film, an episode, or a whole series. */
  const status = (item: BrowseItem, series = false): TileStatus | undefined => {
    const related = series
      ? items.filter(e => e.seriesId === item.seriesId)
      : [item];
    const saved = related.flatMap(e => progress.get(e.path) ?? []);
    if (!series && saved[0]?.available === false)
      return { label: 'Source unavailable', disabled: true };
    const state = sources.get(item.sourceId)?.state;
    if (!series && state && state !== 'online')
      return { label: STATE_LABEL[state], dimmed: true };
    if (saved.some(e => !e.finished)) return { label: 'Resume' };
    if (
      saved.length > 0 &&
      saved.length === related.length &&
      saved.every(e => e.finished)
    )
      return { label: 'Watched' };
  };
  const result = query ? matches : catalog;
  const results = (result?.items ?? []).filter(item => {
    if (!library) return true;
    const entry = progress.get(item.path);
    switch (filter.show) {
      case 'Downloaded':
        return downloaded.has(item.path);
      case 'In progress':
        return !!entry && !entry.finished;
      case 'Unwatched':
        return !entry?.finished;
      case 'Watched':
        return !!entry?.finished;
      default:
        return true;
    }
  });
  const films = results.filter(item => !item.seriesId);
  const series = seriesTiles(results);
  const preview =
    items.find(item => item.id === previewId) ?? continuing[0] ?? items[0];
  const open = (item: BrowseItem) => {
    setSeason(item.season);
    setDetail(item);
  };
  const play = (item: BrowseItem, fromStart = false) =>
    setPlaying({ path: item.path, title: item.title, fromStart });
  const closeSettings = () => {
    setSettings(false);
    refresh();
  };
  const closeCorrection = () => {
    setCorrecting(null);
    // The corrected title may now be another film, or part of a series.
    setDetail(null);
    refresh();
  };
  const screenName = detail ? 'detail-' + (detail.seriesId ?? detail.id) : page;
  function back() {
    const target = document.activeElement as HTMLElement | null;
    if (detail) {
      if (target?.closest('.episodes'))
        focus('[aria-pressed="true"][data-nav-id^="season-"]');
      else if (target?.dataset.navId?.startsWith('season-'))
        focus('[data-nav-id="play"]');
      else setDetail(null);
    } else if (library && target?.closest('.poster-grid'))
      focus('[data-nav-id="filter-Sort"]');
    else if (library && target?.closest('.filters'))
      focus('[aria-current="page"]');
    else if (page === 'Home') {
      const first = target
        ?.closest('.poster-row, .poster-grid')
        ?.querySelector<HTMLElement>('button');
      if (first && first !== target) focusElement(first);
      else focus('[data-nav-id="tab-Home"]');
    } else setPage('Home');
  }

  if (playing)
    return (
      <main
        className="app app--player"
        role="application"
        aria-label="Media centre"
      >
        <PlayerScreen
          path={playing.path}
          title={playing.title}
          fromStart={playing.fromStart}
          attached={playing.attached}
          source={playing.source}
          onBack={closePlayer}
        />
      </main>
    );

  const nav = (
    <nav aria-label="Library">
      {tabs.map(tab => (
        <button
          key={tab}
          data-nav-id={'tab-' + tab}
          data-label={tab}
          aria-current={page === tab ? 'page' : undefined}
          onClick={() => setPage(tab)}
        >
          {tab}
        </button>
      ))}
      {profile && (
        <button
          data-nav-id="profile"
          data-label={profile.name}
          aria-label={`Profile: ${profile.name}. Switch profile`}
          onClick={onSwitchProfile}
        >
          {profile.name}
        </button>
      )}
      <button
        data-nav-id="settings"
        data-label="Settings"
        onClick={() => setSettings(true)}
      >
        Settings
      </button>
    </nav>
  );
  const count = films.length + series.length;
  const announcement = detail
    ? detail.series || detail.title
    : result?.error
      ? 'Library error: ' + result.error
      : page === 'Search' && !text.trim()
        ? 'Search'
        : (library || page === 'Search') && result
          ? `${page}, ${library ? (page === 'Films' ? films.length : series.length) : count} results`
          : page;

  return (
    <main
      className={
        'browse-app' +
        (layout?.navigation === 'side' ? ' browse-app--side' : '')
      }
      role="application"
      aria-label="Media centre"
    >
      {correcting !== null ? (
        <NavScreen
          key="correction"
          name="correction"
          onBack={closeCorrection}
          className="browse"
        >
          <CorrectionScreen fileId={correcting} onBack={closeCorrection} />
        </NavScreen>
      ) : settings ? (
        <NavScreen
          key="settings"
          name="settings"
          onBack={closeSettings}
          className="browse"
        >
          <SettingsScreen
            profile={profile}
            onBack={closeSettings}
            appearance={appearance}
            accessibility={accessibility}
          />
        </NavScreen>
      ) : (
        <NavScreen
          key={screenName}
          name={screenName}
          onBack={back}
          className="browse"
        >
          {detail ? (
            <Detail
              source={sources.get(detail.sourceId)}
              item={detail}
              catalog={items}
              season={season}
              onSeason={setSeason}
              progress={progress}
              recent={recentPaths}
              onPlay={play}
              onBack={() => setDetail(null)}
              onCorrect={
                profile?.role === 'admin'
                  ? item => setCorrecting(item.id)
                  : undefined
              }
            />
          ) : (
            <>
              {nav}
              {appearance.warning && <p role="alert">{appearance.warning}</p>}
              <SourceAlerts sources={[...sources.values()]} />
              {result?.error && (
                <p role="alert">
                  Library error: {result.error}{' '}
                  <button onClick={refresh}>Retry</button>
                </p>
              )}
              {page === 'Home' && (
                <>
                  {/* The grid home has no preview panel of the focused title. */}
                  <header
                    className={
                      gridHome && preview ? 'visually-hidden' : 'preview'
                    }
                  >
                    {preview && !gridHome && <Artwork item={preview} />}
                    <div>
                      {preview ? (
                        gridHome ? (
                          <h1>Home</h1>
                        ) : (
                          <>
                            <h1>{preview.title}</h1>
                            <p>
                              {[preview.year, ...preview.genres]
                                .filter(Boolean)
                                .join(' · ')}
                            </p>
                            <p>{preview.summary}</p>
                          </>
                        )
                      ) : catalog ? (
                        <EmptyHome
                          onAddSource={
                            !catalog.error && profile?.role !== 'viewer'
                              ? () => setSettings(true)
                              : undefined
                          }
                        />
                      ) : (
                        <h1>Loading library…</h1>
                      )}
                    </div>
                  </header>
                  <Widgets />
                  {items.length > 0 && (
                    <>
                      <Tiles
                        grid={gridHome}
                        status={status}
                        label="Continue watching"
                        items={continuing}
                        empty="No videos in progress."
                        onOpen={play}
                        onFocus={item => setPreviewId(item.id)}
                      />
                      <Tiles
                        grid={gridHome}
                        status={status}
                        label="Recently added"
                        items={items.slice(0, 20)}
                        onOpen={open}
                        onFocus={item => setPreviewId(item.id)}
                      />
                      <Tiles
                        grid={gridHome}
                        status={status}
                        label="Films"
                        items={films.slice(0, 20)}
                        onOpen={open}
                        onHeading={() => setPage('Films')}
                        onFocus={item => setPreviewId(item.id)}
                      />
                      <Tiles
                        grid={gridHome}
                        status={item => status(item, true)}
                        label="Series"
                        series
                        items={series.slice(0, 20)}
                        onOpen={open}
                        onHeading={() => setPage('Series')}
                        onFocus={item => setPreviewId(item.id)}
                      />
                    </>
                  )}
                  {(['Music', 'Podcasts'] as const).map(name => (
                    <h2 key={name}>
                      <button
                        data-nav-id={name + '-heading'}
                        data-label={name + ' ›'}
                        onClick={() => setPage(name)}
                      >
                        {name} ›
                      </button>
                    </h2>
                  ))}
                  {/* Reachable with an empty library: sources bring their own titles. */}
                  <h2>
                    <button
                      data-nav-id="Extensions-heading"
                      data-label="Extensions ›"
                      onClick={() => setPage('Extensions')}
                    >
                      Extensions ›
                    </button>
                  </h2>
                </>
              )}
              {library && (
                <>
                  <h1>{page}</h1>
                  <FilterBar
                    value={filter}
                    items={items.filter(item =>
                      page === 'Series' ? !!item.seriesId : !item.seriesId,
                    )}
                    onChange={value =>
                      setFilters({ ...filters, [page]: value })
                    }
                  />
                  {result && !result.error && (
                    <Tiles
                      status={item => status(item, page === 'Series')}
                      grid
                      hideHeading
                      label={page}
                      series={page === 'Series'}
                      items={page === 'Films' ? films : series}
                      onOpen={open}
                    />
                  )}
                </>
              )}
              {page === 'Search' && (
                <>
                  <h1>Search</h1>
                  <div
                    className="search-layout"
                    onKeyDownCapture={e => {
                      const key = e.target as HTMLElement;
                      if (
                        e.key === 'ArrowRight' &&
                        key.closest('.entry-keys') &&
                        !key.nextElementSibling &&
                        document.querySelector('.search-results button')
                      ) {
                        e.preventDefault();
                        e.stopPropagation();
                        focus('.search-results button');
                      }
                    }}
                  >
                    <TextField
                      id="library-search"
                      label="Search films, series and music"
                      kind="search"
                      defaultFocus
                      value={text}
                      onChange={setText}
                    />
                    <div className="search-results">
                      {text.trim() && result && !result.error && (
                        <>
                          {films.length > 0 && (
                            <Tiles
                              status={status}
                              label="Films"
                              items={films}
                              onOpen={open}
                            />
                          )}
                          {series.length > 0 && (
                            <Tiles
                              status={item => status(item, true)}
                              label="Series"
                              series
                              items={series}
                              onOpen={open}
                            />
                          )}
                          {count === 0 && <p>No films or series found.</p>}
                          <MusicResults text={text} revision={revision} />
                        </>
                      )}
                    </div>
                  </div>
                </>
              )}
              {page === 'Extensions' && (
                <>
                  <h1>Extensions</h1>
                  <Sources
                    onPlay={(extension, item) =>
                      setPlaying({
                        path: `extension:${extension}/${item.id}`,
                        title: item.title,
                        source: { extension, item: item.id },
                      })
                    }
                  />
                </>
              )}
              {page === 'Music' && <MusicPage revision={revision} />}
              {page === 'Podcasts' && <PodcastsPage />}
              {page === 'My list' && (
                <>
                  <h1>My list</h1>
                  <MyList
                    catalog={items}
                    onOpen={open}
                    onPlay={({ path, title }) => setPlaying({ path, title })}
                  />
                </>
              )}
              {!library &&
                ![
                  'Home',
                  'Search',
                  'My list',
                  'Music',
                  'Podcasts',
                  'Extensions',
                  'Downloads',
                ].includes(page) && (
                  <>
                    <h1>{page}</h1>
                    <p>Coming soon.</p>
                  </>
                )}
              {page === 'Downloads' && (
                <DownloadsPage
                  onPlay={({ path, title }) => setPlaying({ path, title })}
                />
              )}
            </>
          )}
          <Announcer id={revision} message={announcement} />
          <Announcer id={0} message={notice} />
        </NavScreen>
      )}
    </main>
  );
}

export default App;
