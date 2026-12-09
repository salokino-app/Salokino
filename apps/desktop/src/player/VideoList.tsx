import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { libraryMedia, libraryPoster, onLibraryMetadata, onLibraryScan, type MediaItem } from "../api/library";
import { onWatchChanged, setAutoplay, watchState, type WatchState } from "../api/watch";
import { playerVideos, type VideoLibrary } from "../api/player";
import { formatTime, titleFromPath } from "./format";
import { Announcer } from "../Announcer";

function Poster({ path }: { path: string }) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let active = true;
    let objectUrl = "";
    libraryPoster(path).then((bytes) => {
      if (active) {
        objectUrl = URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" }));
        setUrl(objectUrl);
      }
    }).catch(() => { if (active) setUrl(""); });
    return () => {
      active = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [path]);
  return url ? <img src={url} alt="" width={92} /> : null;
}

/** Until the series detail page lands, each in-progress video has both playback choices here. */
export function VideoList({ onPlay }: { onPlay: (path: string, title: string, fromStart?: boolean) => void }) {
  const [library, setLibrary] = useState<VideoLibrary>({ dirs: [], files: [] });
  const [media, setMedia] = useState<MediaItem[]>([]);
  const [watch, setWatch] = useState<WatchState>();
  const [filter, setFilter] = useState("All");
  const [error, setError] = useState("");
  const [libraryError, setLibraryError] = useState("");
  const [watchError, setWatchError] = useState("");
  const revision = useRef(0);
  const generation = useRef(0);
  const folders = useRef(0);
  const [updates, setUpdates] = useState(0);

  const refreshWatch = useCallback(() => {
    const request = ++revision.current;
    watchState().then((state) => {
      if (request === revision.current) {
        setWatch(state);
        setWatchError("");
      }
    }).catch((reason: unknown) => {
      if (request === revision.current) setWatchError(String(reason));
    });
  }, []);

  const refreshLibrary = useCallback((announce = false) => {
    const request = ++generation.current;
    libraryMedia("video")
      .then((items) => {
        if (request !== generation.current) return;
        setMedia(items);
        if (announce) setUpdates((count) => count + 1);
        setLibraryError("");
      })
      .catch((reason: unknown) => { if (request === generation.current) setLibraryError(String(reason)); });
    refreshWatch();
  }, [refreshWatch]);

  const refresh = useCallback(() => {
    const id = ++folders.current;
    playerVideos()
      .then((videos) => {
        if (id !== folders.current) return;
        setLibrary(videos);
        setError("");
      })
      .catch((reason: unknown) => { if (id === folders.current) setError(String(reason)); });
    refreshLibrary();
  }, [refreshLibrary]);

  useEffect(() => {
    const changed = onWatchChanged(refreshWatch);
    void changed.then(refreshWatch).catch((reason: unknown) => setWatchError(String(reason)));
    refresh();
    const metadata = onLibraryMetadata(() => refreshLibrary(true));
    const scan = onLibraryScan((event) => {
      if (event.state === "done") refreshLibrary();
    });
    return () => {
      ++revision.current;
      ++generation.current;
      ++folders.current;
      void metadata.then((stop) => stop()).catch(() => {});
      void changed.then((stop) => stop()).catch(() => {});
      void scan.then((stop) => stop());
    };
  }, [refresh, refreshWatch, refreshLibrary]);

  const progress = new Map(watch?.progress.map((p) => [p.path, p]));
  const shown = (path: string) => filter === "All" || (filter === "Watched") === Boolean(progress.get(path)?.finished);
  const indexedPaths = new Set(media.map((item) => item.path));
  const loose = library.files.filter((path) => !indexedPaths.has(path) && shown(path));
  const indexed = media.filter((item) => shown(item.path));
  const count = loose.length + indexed.length;
  const play = (path: string) => onPlay(path, titleFromPath(path));

  /** Play and "Play from start" buttons with the saved state of a video. */
  const playButtons = (path: string, title: string, label: ReactNode, describedBy?: string) => {
    const saved = progress.get(path);
    const resume = saved && !saved.finished;
    return (
      <>
        <button disabled={saved?.available === false} onClick={() => onPlay(path, title)} aria-describedby={describedBy}>
          {label}{resume && ` · Resume from ${formatTime(Math.max(0, saved.positionMs / 1000 - 5))}`}
          {saved?.finished && " · Watched"}{saved?.available === false && " · Source unavailable"}
        </button>
        {resume && <button disabled={!saved.available} aria-label={`Play ${title} from start`}
          onClick={() => onPlay(path, title, true)}>Play from start</button>}
      </>
    );
  };

  return (
    <section className="videos" aria-label="Videos">
      <h2>Continue watching</h2>
      <ul className="videos__list">
        {watch?.continueWatching.map(({ path, available }) => (
          <li key={path}>
            <button disabled={!available} onClick={() => play(path)}>
              {titleFromPath(path)}{available ? "" : " · Source unavailable"}
            </button>
          </li>
        ))}
      </ul>
      {watch?.continueWatching.length === 0 && <p>No videos to continue.</p>}
      <h2>Videos</h2>
      {watch && <button aria-pressed={watch.autoplay} onClick={() =>
        void setAutoplay(!watch.autoplay).then(refreshWatch).catch((e: unknown) => setWatchError(String(e)))}>
        Play the next episode automatically · {watch.autoplay ? "On" : "Off"}
      </button>}
      <div role="group" aria-label="Watch status">
        {["All", "Watched", "Unwatched"].map((value) =>
          <button key={value} aria-pressed={filter === value} onClick={() => setFilter(value)}>{value}</button>
        )}
      </div>
      <p className="videos__info">
        Videos folders: {library.dirs.join(", ") || "unknown"}{" "}
        <button type="button" onClick={refresh}>Refresh</button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {libraryError && <p className="videos__info">Library error: {libraryError}</p>}
      {watchError && <Announcer role="alert" className="videos__info" message={watchError} id={0} />}
      {!error && !libraryError && library.files.length === 0 && media.length === 0 && (
        <p className="videos__info">No video yet: drop files in one of the folders above, then Refresh.</p>
      )}
      <ul className="videos__list">
        {loose.map((path) => {
          const title = titleFromPath(path);
          return <li key={path}>{playButtons(path, title, title)}</li>;
        })}
        {indexed.map((item) => (
          <li key={`library-${item.id}`}>
            {playButtons(item.path, item.title, <>
              {item.posterPath && <Poster key={item.posterPath} path={item.posterPath} />}
              {item.title} {item.year && `(${item.year})`}
            </>, `details-${item.id}`)}
            <div id={`details-${item.id}`}>
              {item.ageRating != null && (item.ageRating === 0 ? "All audiences" : `${item.ageRating}+`)}
              {item.certification && ` (${item.certificationRegion} ${item.certification})`}
              {item.summary && <p>{item.summary}</p>}
            </div>
          </li>
        ))}
      </ul>
      {filter !== "All" && <Announcer message={`${count} ${filter.toLowerCase()} videos`} id={count} />}
      <Announcer id={updates} message={updates ? "Library metadata refreshed." : ""} />
      <p>This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
    </section>
  );
}
