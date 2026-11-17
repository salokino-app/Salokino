import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  onPlayerState,
  playerCommand,
  playerVideos,
  playerSnapshot,
  type PlayerState,
  type VideoLibrary,
} from "./api/player";

function formatTime(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

async function toggleFullscreen() {
  const window = getCurrentWindow();
  await window.setFullscreen(!(await window.isFullscreen()));
}

function refreshVideos(
  setLibrary: (library: VideoLibrary) => void,
  setLibraryError: (error: string) => void,
) {
  playerVideos()
    .then((library) => {
      setLibrary(library);
      setLibraryError("");
    })
    .catch((error) => setLibraryError(String(error)));
}

/** Overlay controls drawn by React over the libmpv video (spike for #41). */
export function PlayerSpike() {
  const [library, setLibrary] = useState<VideoLibrary>({ dir: "", files: [] });
  const [libraryError, setLibraryError] = useState("");
  const [paused, setPaused] = useState(true);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [filename, setFilename] = useState("");
  const [lastKey, setLastKey] = useState("");

  useEffect(() => {
    refreshVideos(setLibrary, setLibraryError);
    const apply = (state: PlayerState) => {
      switch (state.name) {
        case "pause":
          setPaused(state.value);
          break;
        case "time-pos":
          setPosition(state.value);
          break;
        case "duration":
          setDuration(state.value);
          break;
        case "filename":
          setFilename(state.value);
          break;
      }
    };
    const unlisten = onPlayerState(apply);
    // Subscribe first, then read the state, so no change falls in between.
    unlisten
      .then(() => playerSnapshot())
      .then((states) => states.forEach(apply))
      .catch(console.error);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      setLastKey(event.key);
      if (event.target instanceof HTMLButtonElement && event.key === " ") return;
      switch (event.key) {
        case " ":
          void playerCommand("cycle", ["pause"]);
          break;
        case "ArrowLeft":
          void playerCommand("seek", ["-5", "relative+exact"]);
          break;
        case "ArrowRight":
          void playerCommand("seek", ["5", "relative+exact"]);
          break;
        case "f":
          void toggleFullscreen();
          break;
        case "Escape":
          void getCurrentWindow().setFullscreen(false);
          break;
        default:
          return;
      }
      event.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <section className="player" aria-label="Player spike">
      <p className="player__info">
        Videos folder: {library.dir || "unknown"}{" "}
        <button type="button" onClick={() => refreshVideos(setLibrary, setLibraryError)}>
          Refresh
        </button>
      </p>
      {libraryError && <p className="player__info">Videos folder error: {libraryError}</p>}
      {!libraryError && library.files.length === 0 && (
        <p className="player__info">No video yet: drop files in the folder above, then Refresh.</p>
      )}
      <ul className="player__fixtures">
        {library.files.map((path) => (
          <li key={path}>
            <button type="button" onClick={() => void playerCommand("loadfile", [path])}>
              {path.split(/[\\/]/).pop()}
            </button>
          </li>
        ))}
      </ul>
      <div className="player__bar">
        <button type="button" onClick={() => void playerCommand("seek", ["-5", "relative+exact"])}>
          −5 s
        </button>
        <button type="button" onClick={() => void playerCommand("cycle", ["pause"])}>
          {paused ? "Play" : "Pause"}
        </button>
        <button type="button" onClick={() => void playerCommand("seek", ["5", "relative+exact"])}>
          +5 s
        </button>
        <button type="button" onClick={() => void playerCommand("stop")}>
          Stop
        </button>
        <button type="button" onClick={() => void toggleFullscreen()}>
          Fullscreen
        </button>
        <span className="player__info" aria-live="polite">
          {filename || "No file"} · {formatTime(position)} / {formatTime(duration)}
        </span>
        <span className="player__info">Last key: {lastKey || "none"}</span>
      </div>
    </section>
  );
}
