import { useCallback, useEffect, useRef, useState } from "react";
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

  // Only the latest request may update the list: an older Refresh that
  // finishes last, or one that finishes after unmount, is ignored.
  const request = useRef(0);

  const refresh = useCallback(() => {
    const id = ++request.current;
    playerVideos()
      .then((videos) => {
        if (id !== request.current) return;
        setLibrary(videos);
        setError("");
      })
      .catch((reason: unknown) => {
        if (id === request.current) setError(String(reason));
      });
    refreshLibrary();
  }, [refreshLibrary]);

  useEffect(() => {
    refresh();
    return () => {
      request.current++;
    };
  }, [refresh]);

  // A finished scan changes what the library holds.
  useEffect(() => {
    const unlisten = onLibraryScan((event) => {
      if (event.state === "done") refreshLibrary();
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refreshLibrary]);

  return (
    <section className="videos" aria-label="Videos">
      <p className="videos__info">
        Videos folders: {library.dirs.join(", ") || "unknown"}{" "}
        <button type="button" onClick={refresh}>
          Refresh
        </button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {libraryError && <p className="videos__info">Library error: {libraryError}</p>}
      {!error && !libraryError && library.files.length === 0 && media.length === 0 && (
        <p className="videos__info">No video yet: drop files in one of the folders above, then Refresh.</p>
      )}
      <ul className="videos__list">
        {library.files.map((path) => {
          const title = titleFromPath(path);
          return (
            <li key={path}>
              <button type="button" onClick={() => onPlay(path, title)}>
                {title}
              </button>
            </li>
          );
        })}
        {media.map((item) => {
          const title = titleFromPath(item.path);
          return (
            <li key={`library-${item.id}`}>
              <button type="button" onClick={() => onPlay(item.path, title)}>
                {title}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
