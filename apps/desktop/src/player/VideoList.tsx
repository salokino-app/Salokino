import { useCallback, useEffect, useRef, useState } from "react";
import { libraryMedia, onLibraryScan, type MediaItem } from "../api/library";
import { onWatchChanged, setAutoplay, watchState, type WatchState } from "../api/watch";
import { playerVideos, type VideoLibrary } from "../api/player";
import { formatTime, titleFromPath } from "./format";
import { Announcer } from "../Announcer";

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

  const refreshLibrary = useCallback(() => {
    libraryMedia("video")
      .then((items) => {
        setMedia(items);
        setLibraryError("");
      })
      .catch((reason: unknown) => setLibraryError(String(reason)));
    refreshWatch();
  }, [refreshWatch]);

  const refresh = useCallback(() => {
    playerVideos()
      .then((videos) => {
        setLibrary(videos);
        setError("");
      })
      .catch((reason: unknown) => setError(String(reason)));
    refreshLibrary();
  }, [refreshLibrary]);

  useEffect(() => {
    const changed = onWatchChanged(refreshWatch);
    void changed.then(refreshWatch).catch((reason: unknown) => setWatchError(String(reason)));
    refresh();
    const scan = onLibraryScan((event) => {
      if (event.state === "done") refreshLibrary();
    });
    return () => {
      ++revision.current;
      void changed.then((stop) => stop()).catch(() => {});
      void scan.then((stop) => stop());
    };
  }, [refresh, refreshWatch, refreshLibrary]);

  const progress = new Map(watch?.progress.map((p) => [p.path, p]));
  const paths = [...new Set([...library.files, ...media.map((item) => item.path)])]
    .filter((path) => filter === "All" || (filter === "Watched") === Boolean(progress.get(path)?.finished));
  const play = (path: string) => onPlay(path, titleFromPath(path));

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
        {paths.map((path) => {
          const saved = progress.get(path);
          const resume = saved && !saved.finished;
          return (
            <li key={path}>
              <button disabled={saved?.available === false} onClick={() => play(path)}>
                {titleFromPath(path)}{resume && ` · Resume from ${formatTime(Math.max(0, saved.positionMs / 1000 - 5))}`}
                {saved?.finished && " · Watched"}{saved?.available === false && " · Source unavailable"}
              </button>
              {resume && <button disabled={!saved.available} aria-label={`Play ${titleFromPath(path)} from start`}
                onClick={() => onPlay(path, titleFromPath(path), true)}>Play from start</button>}
            </li>
          );
        })}
      </ul>
      {filter !== "All" && <Announcer message={`${paths.length} ${filter.toLowerCase()} videos`} id={paths.length} />}
    </section>
  );
}
