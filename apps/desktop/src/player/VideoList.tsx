import { useCallback, useEffect, useRef, useState } from "react";
import { Announcer } from "../Announcer";
import { libraryMedia, libraryPoster, onLibraryMetadata, onLibraryScan, type MediaItem } from "../api/library";
import { playerVideos, type VideoLibrary } from "../api/player";
import { titleFromPath } from "./format";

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

  const generation = useRef(0);
  const [updates, setUpdates] = useState(0);
  const refreshLibrary = useCallback((announce = false) => {
    const request = ++generation.current;
    return libraryMedia("video")
      .then((items) => {
        if (request !== generation.current) return;
        setMedia(items);
        if (announce) setUpdates((count) => count + 1);
        setLibraryError("");
      })
      .catch((reason: unknown) => { if (request === generation.current) setLibraryError(String(reason)); });
  }, []);

  // Only the latest request may update the list: an older Refresh that
  // finishes last, or one that finishes after unmount, is ignored.
  const request = useRef(0);

  const refreshFolders = useCallback(() => {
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
  }, []);

  useEffect(() => {
    refreshFolders();
    return () => {
      request.current++;
    };
  }, [refreshFolders]);

  // A finished scan changes what the library holds.
  useEffect(() => {
    let active = true;
    const metadata = onLibraryMetadata(() => refreshLibrary(true));
    const unlisten = onLibraryScan((event) => {
      if (event.state === "done") refreshLibrary();
    });
    Promise.all([metadata, unlisten]).then(() => { if (active) refreshLibrary(); });
    return () => {
      active = false;
      metadata.then((stop) => stop());
      unlisten.then((stop) => stop());
    };
  }, [refreshLibrary]);

  const indexedPaths = new Set(media.map((item) => item.path));
  return (
    <section className="videos" aria-label="Videos">
      <p className="videos__info">
        Videos folders: {library.dirs.join(", ") || "unknown"}{" "}
        <button type="button" onClick={() => { refreshFolders(); refreshLibrary(); }}>
          Refresh
        </button>
      </p>
      {error && <p className="videos__info">Videos folder error: {error}</p>}
      {libraryError && <p className="videos__info">Library error: {libraryError}</p>}
      {!error && !libraryError && library.files.length === 0 && media.length === 0 && (
        <p className="videos__info">No video yet: drop files in one of the folders above, then Refresh.</p>
      )}
      <ul className="videos__list">
        {library.files.filter((path) => !indexedPaths.has(path)).map((path) => {
          const title = titleFromPath(path);
          return (
            <li key={path}>
              <button type="button" onClick={() => onPlay(path, title)}>
                {title}
              </button>
            </li>
          );
        })}
        {media.map((item) => (
          <li key={`library-${item.id}`}>
            <button type="button" onClick={() => onPlay(item.path, item.title)} aria-describedby={`details-${item.id}`}>
              {item.posterPath && <Poster key={item.posterPath} path={item.posterPath} />}
              {item.title} {item.year && `(${item.year})`}
            </button>
            <div id={`details-${item.id}`}>
              {item.ageRating != null && (item.ageRating === 0 ? "All audiences" : `${item.ageRating}+`)}
              {item.certification && ` (${item.certificationRegion} ${item.certification})`}
              {item.summary && <p>{item.summary}</p>}
            </div>
          </li>
        ))}
      </ul>
      <Announcer id={updates} message={updates ? "Library metadata refreshed." : ""} />
      <p>This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
    </section>
  );
}
