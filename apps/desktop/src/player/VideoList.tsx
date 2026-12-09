import { useCallback, useEffect, useState } from "react";
import { TextField } from "../input/TextField";
import { playerVideos, type VideoLibrary } from "../api/player";
import { titleFromPath } from "./format";

/**
 * Lists the videos in the folder next to the app and in the user's own videos
 * folder (`Vidéos` on a French Windows). Stands in for
 * the library (#27, #56) until it exists: choosing a video starts playback.
 */
export function VideoList({
  onPlay,
  query,
  onQueryChange,
}: {
  onPlay: (path: string, title: string) => void;
  /** Kept by the parent so the search survives watching a video. */
  query: string;
  onQueryChange: (query: string) => void;
}) {
  const [library, setLibrary] = useState<VideoLibrary>({ dirs: [], files: [] });
  const [error, setError] = useState("");

  const refresh = useCallback(() => {
    playerVideos()
      .then((videos) => {
        setLibrary(videos);
        setError("");
      })
      .catch((reason: unknown) => setError(String(reason)));
  }, []);

  useEffect(refresh, [refresh]);

  const matches = library.files.filter((path) =>
    titleFromPath(path).toLowerCase().includes(query.trim().toLowerCase())
  );

  return (
    <section className="videos" aria-label="Videos">
      <p className="videos__info">
        Videos folders: {library.dirs.join(", ") || "unknown"}{" "}
        <button type="button" data-nav-id="refresh" onClick={refresh}>
          Refresh
        </button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {!error && library.files.length === 0 && (
        <p className="videos__info">No video yet: drop files in one of the folders above, then Refresh.</p>
      )}
      <TextField
        label="Search videos"
        kind="search"
        value={query}
        onChange={onQueryChange}
      />
      {!error && library.files.length > 0 && !matches.length && (
        <p>No matching videos.</p>
      )}
      <ul className="videos__list">
        {matches.map((path) => {
          const title = titleFromPath(path);
          return (
            <li key={path}>
              <button type="button" data-nav-id={path} onClick={() => onPlay(path, title)}>
                {title}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
