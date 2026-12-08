import { useCallback, useEffect, useState } from "react";
import { TextField } from "../input/TextField";
import { libraryMedia, onLibraryScan, type MediaItem } from "../api/library";
import { playerVideos, type VideoLibrary } from "../api/player";
import { titleFromPath } from "./format";

/**
 * Lists the videos in the folder next to the app and in the user's own videos
 * folder (`Vidéos` on a French Windows). Stands in for
 * the library (#56) until it exists, then the videos of the library sources
 * added in the settings (#27). Choosing a video starts playback.
 */
export function VideoList({ onPlay }: { onPlay: (path: string, title: string) => void }) {
  const [query, setQuery] = useState("");
  const [library, setLibrary] = useState<VideoLibrary>({ dirs: [], files: [] });
  const [media, setMedia] = useState<MediaItem[]>([]);
  const [error, setError] = useState("");
  const [libraryError, setLibraryError] = useState("");

  const refreshLibrary = useCallback(() => {
    libraryMedia("video")
      .then((items) => {
        setMedia(items);
        setLibraryError("");
      })
      .catch((reason: unknown) => setLibraryError(String(reason)));
  }, []);

  const refresh = useCallback(() => {
    playerVideos()
      .then((videos) => {
        setLibrary(videos);
        setError("");
      })
      .catch((reason: unknown) => setError(String(reason)));
    refreshLibrary();
  }, [refreshLibrary]);

  useEffect(refresh, [refresh]);

  // A finished scan changes what the library holds.
  useEffect(() => {
    const unlisten = onLibraryScan((event) => {
      if (event.state === "done") refreshLibrary();
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refreshLibrary]);

  const matching = (path: string) =>
    titleFromPath(path).toLowerCase().includes(query.trim().toLowerCase());
  const files = library.files.filter(matching);
  const items = media.filter((item) => matching(item.path));

  return (
    <section className="videos" aria-label="Videos">
      <p className="videos__info">
        Videos folders: {library.dirs.join(", ") || "unknown"}{" "}
        <button type="button" data-nav-id="refresh" onClick={refresh}>
          Refresh
        </button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {libraryError && <p className="videos__info">Library error: {libraryError}</p>}
      {!error && !libraryError && library.files.length === 0 && media.length === 0 && (
        <p className="videos__info">No video yet: drop files in one of the folders above, then Refresh.</p>
      )}
      <TextField
        label="Search videos"
        kind="search"
        value={query}
        onChange={setQuery}
      />
      {(library.files.length > 0 || media.length > 0) && files.length === 0 && items.length === 0 && (
        <p>No matching videos.</p>
      )}
      <ul className="videos__list">
        {files.map((path) => {
          const title = titleFromPath(path);
          return (
            <li key={path}>
              <button type="button" data-nav-id={path} onClick={() => onPlay(path, title)}>
                {title}
              </button>
            </li>
          );
        })}
        {items.map((item) => {
          const title = titleFromPath(item.path);
          return (
            <li key={`library-${item.id}`}>
              <button type="button" data-nav-id={`library-${item.id}`} onClick={() => onPlay(item.path, title)}>
                {title}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
