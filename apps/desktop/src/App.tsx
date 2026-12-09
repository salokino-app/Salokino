import { useEffect, useMemo, useState } from "react";
import { Announcer } from "./Announcer";
import { getAppInfo } from "./api/app";
import { onRecognition, type BrowseItem, type BrowseQuery } from "./api/browse";
import { onLibraryScan } from "./api/library";
import { Detail } from "./browse/Detail";
import { FilterBar, type Filters } from "./browse/Filters";
import { Artwork, seriesTiles, Tiles } from "./browse/Tiles";
import { readHistory, recordProgress } from "./browse/history";
import { useBrowse } from "./browse/useBrowse";
import { TextField } from "./input/TextField";
import { NavScreen } from "./nav/NavScreen";
import { focusElement } from "./nav/focus";
import { PlayerScreen } from "./player/PlayerScreen";
import { SourcesSettings } from "./settings/SourcesSettings";
import "./browse/browse.css";

const tabs = ["Home", "Films", "Series", "Music", "Podcasts", "My list", "Search"] as const;
type Page = typeof tabs[number] | "Extensions";
const recent: BrowseQuery = { sort: "recent" };
const defaults: Filters = {};

function focus(selector: string) {
  const element = document.querySelector<HTMLElement>(selector);
  if (element) focusElement(element);
}

function App() {
  const [page, setPage] = useState<Page>("Home");
  const [settings, setSettings] = useState(false);
  const [detail, setDetail] = useState<BrowseItem | null>(null);
  const [season, setSeason] = useState<number | null>(null);
  const [playing, setPlaying] = useState<{ item: BrowseItem; start: number } | null>(null);
  const [history, setHistory] = useState(readHistory);
  const [previewId, setPreviewId] = useState<number>();
  const [text, setText] = useState("");
  const [filters, setFilters] = useState<Partial<Record<Page, Filters>>>({});
  const [returnTo, setReturnTo] = useState<string>();
  const [revision, setRevision] = useState(0);
  const refresh = () => setRevision(n => n + 1);
  useEffect(() => {
    getAppInfo().then(info => { document.title = info.name; }).catch(console.error);
    const subscriptions = [
      onLibraryScan(event => { if (event.state === "done") refresh(); }),
      onRecognition(refresh),
    ];
    return () => { subscriptions.forEach(sub => { void sub.then(stop => stop()).catch(console.error); }); };
  }, []);

  // A stale return target must not steal focus once the user navigates elsewhere.
  useEffect(() => setReturnTo(undefined), [page, detail?.id]);

  const library = page === "Films" || page === "Series";
  const filter = filters[page] ?? defaults;
  const query = useMemo((): BrowseQuery | null => {
    if (page === "Search" && text.trim()) return { text, sort: "title" };
    if (library) return { genre: filter.genre, year: filter.year, sourceId: filter.sourceId, sort: filter.sort };
    return null;
  }, [page, library, filter, text]);
  const catalog = useBrowse(recent, revision);
  const matches = useBrowse(query, revision);
  const items = catalog?.items ?? [];
  const paths = new Map(items.map(item => [item.path, item]));
  const progress = new Map(history.map(entry => [entry.path, entry]));
  const continuing = history.flatMap(entry => {
    const item = paths.get(entry.path);
    return item && !entry.finished ? [item] : [];
  });
  const result = query ? matches : catalog;
  const results = (result?.items ?? []).filter(item => {
    if (!library) return true;
    const entry = progress.get(item.path);
    switch (filter.show) {
      case "Downloaded": return false; // Downloads are not a local-folder source.
      case "In progress": return !!entry && !entry.finished;
      case "Unwatched": return !entry?.finished;
      default: return true;
    }
  });
  const films = results.filter(item => !item.seriesId);
  const series = seriesTiles(results);
  const preview = items.find(item => item.id === previewId) ?? continuing[0] ?? items[0];
  const open = (item: BrowseItem) => { setSeason(item.season); setDetail(item); };
  const play = (item: BrowseItem) => {
    const entry = progress.get(item.path);
    const id = (document.activeElement as HTMLElement | null)?.dataset.navId;
    setReturnTo(id ? `[data-nav-id="${CSS.escape(id)}"]` : undefined);
    setPlaying({ item, start: entry && !entry.finished ? entry.position : 0 });
  };
  const closeSettings = () => { setSettings(false); refresh(); };
  const screenName = detail ? "detail-" + (detail.seriesId ?? detail.id) : page;
  function back() {
    const target = document.activeElement as HTMLElement | null;
    if (detail) {
      if (target?.closest(".episodes")) focus('[aria-pressed="true"][data-nav-id^="season-"]');
      else if (target?.dataset.navId?.startsWith("season-")) focus('[data-nav-id="play"]');
      else setDetail(null);
    } else if (library && target?.closest(".poster-grid")) focus('[data-nav-id="filter-Sort"]');
    else if (library && target?.closest(".filters")) focus('[aria-current="page"]');
    else if (page === "Home") {
      const first = target?.closest(".poster-row")?.querySelector<HTMLElement>("button");
      if (first && first !== target) focusElement(first);
      else focus('[data-nav-id="tab-Home"]');
    } else setPage("Home");
  }

  if (playing) return <main className="app app--player" role="application" aria-label="Media centre">
    <PlayerScreen path={playing.item.path} title={playing.item.title} startAt={playing.start}
      onBack={(position, duration) => {
        setHistory(recordProgress(history, playing.item.path, position, duration));
        setPlaying(null);
      }} />
  </main>;

  const nav = <nav aria-label="Library">
    {tabs.map(tab => <button key={tab} data-nav-id={"tab-" + tab}
      aria-current={page === tab ? "page" : undefined} onClick={() => setPage(tab)}>{tab}</button>)}
    <button data-nav-id="settings" onClick={() => setSettings(true)}>Settings</button>
  </nav>;
  const count = films.length + series.length;
  const announcement = detail ? detail.series || detail.title : result?.error ? "Library error: " + result.error :
    page === "Search" && !text.trim() ? "Search" : (library || page === "Search") && result ?
    `${page}, ${library ? (page === "Films" ? films.length : series.length) : count} results` : page;

  return <main className="browse-app" role="application" aria-label="Media centre">
    {settings ? <NavScreen key="settings" name="settings" onBack={closeSettings} className="browse">
      <SourcesSettings onBack={closeSettings} />
    </NavScreen> : <NavScreen key={screenName} name={screenName} onBack={back} className="browse"
      initialFocus={returnTo ?? (page === "Search" && !detail ? "#library-search" : undefined)}>
      {detail ? <Detail item={detail} catalog={items} season={season} onSeason={setSeason}
        onPlay={play} onBack={() => setDetail(null)} /> : <>
        {nav}
        {result?.error && <p role="alert">Library error: {result.error} <button onClick={refresh}>Retry</button></p>}
        {page === "Home" && <>
          <header className="preview">
            {preview && <Artwork item={preview} />}
            <div><h1>{preview?.title ?? (catalog ? "Your library is empty" : "Loading library…")}</h1>
              {preview ? <><p>{[preview.year, ...preview.genres].filter(Boolean).join(" · ")}</p>
                <p>{preview.summary}</p></> : catalog && !catalog.error &&
                <button data-nav-id="add-source" onClick={() => setSettings(true)}>Add a source</button>}
            </div>
          </header>
          {items.length > 0 && <>
            <Tiles label="Continue watching" items={continuing} empty="No videos in progress." onOpen={play}
              onFocus={item => setPreviewId(item.id)} />
            <Tiles label="Recently added" items={items.slice(0, 20)} onOpen={open} onFocus={item => setPreviewId(item.id)} />
            <Tiles label="Films" items={films.slice(0, 20)} onOpen={open} onHeading={() => setPage("Films")} onFocus={item => setPreviewId(item.id)} />
            <Tiles label="Series" series items={series.slice(0, 20)} onOpen={open} onHeading={() => setPage("Series")} onFocus={item => setPreviewId(item.id)} />
            {(["Music", "Podcasts", "Extensions"] as const).map(name => <h2 key={name}>
              <button data-nav-id={name + "-heading"} onClick={() => setPage(name)}>{name} ›</button></h2>)}
          </>}
        </>}
        {library && <>
          <h1>{page}</h1>
          <FilterBar value={filter} items={items.filter(item => page === "Series" ? !!item.seriesId : !item.seriesId)}
            onChange={value => setFilters({ ...filters, [page]: value })} />
          {result && !result.error && <Tiles grid label={page} series={page === "Series"} items={page === "Films" ? films : series} onOpen={open} />}
        </>}
        {page === "Search" && <>
          <h1>Search</h1>
          <div className="search-layout" onKeyDownCapture={e => {
            const key = e.target as HTMLElement;
            if (e.key === "ArrowRight" && key.closest(".entry-keys") && !key.nextElementSibling &&
              document.querySelector(".search-results button")) {
              e.preventDefault(); e.stopPropagation(); focus(".search-results button");
            }
          }}>
            <TextField id="library-search" label="Search films and series" kind="search" value={text} onChange={setText} />
            <div className="search-results">{text.trim() && result && !result.error && <>
              {films.length > 0 && <Tiles label="Films" items={films} onOpen={open} />}
              {series.length > 0 && <Tiles label="Series" series items={series} onOpen={open} />}
              {count === 0 && <p>No matches.</p>}
            </>}</div>
          </div>
        </>}
        {!library && page !== "Home" && page !== "Search" && <><h1>{page}</h1><p>Coming soon.</p></>}
      </>}
      <Announcer id={revision} message={announcement} />
    </NavScreen>}
  </main>;
}

export default App;
