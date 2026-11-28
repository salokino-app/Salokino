import { useCallback, useEffect, useState } from "react";
import { playerVideos, type VideoLibrary } from "../api/player";
import { titleFromPath } from "./format";

/**
 * Lists the videos dropped in the videos folder next to the app. Stands in for
 * the library (#27, #56) until it exists: choosing a video starts playback.
 */
export function VideoList({ onPlay }: { onPlay: (path: string, title: string) => void }) {
  const [library, setLibrary] = useState<VideoLibrary>({ dir: "", files: [] });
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

  return (
    <section className="videos" aria-label="Videos">
      <p className="videos__info">
        Videos folder: {library.dir || "unknown"}{" "}
        <button type="button" onClick={refresh}>
          Refresh
        </button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {!error && library.files.length === 0 && (
        <p className="videos__info">No video yet: drop files in the folder above, then Refresh.</p>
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
      </ul>
    </section>
  );
}
