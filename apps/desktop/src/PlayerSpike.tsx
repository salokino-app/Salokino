import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Announcer } from "./Announcer";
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
  // Spoken by screen readers. Only discrete events go here, never the clock,
  // which changes several times per second.
  const [announcement, setAnnouncementState] = useState({ message: "", id: 0 });
  const setAnnouncement = (message: string) =>
    setAnnouncementState((previous) => ({ message, id: previous.id + 1 }));
  const position$ = useRef(0);
  const duration$ = useRef(0);

  useEffect(() => {
    refreshVideos(setLibrary, setLibraryError);
    const apply = (state: PlayerState) => {
      switch (state.name) {
        case "pause":
          setPaused(state.value);
          setAnnouncement(
            state.value ? `Paused at ${formatTime(position$.current)}` : "Playing",
          );
          break;
        case "time-pos":
          position$.current = state.value;
          setPosition(state.value);
          break;
        case "duration":
          duration$.current = state.value;
          setDuration(state.value);
          break;
        case "filename":
          setFilename(state.value);
          setAnnouncement(`Loaded ${state.value}`);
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

  const seek = (seconds: number) => {
    void playerCommand("seek", [String(seconds), "relative+exact"]).then(() =>
      // Let mpv report the new position before announcing it.
      setTimeout(
        () =>
          setAnnouncement(
            `${formatTime(position$.current)} of ${formatTime(duration$.current)}`,
          ),
        300,
      ),
    );
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      setLastKey(event.key);
      const target = event.target;
      // Keys typed in a form or a dialog belong to it, not to the player.
      if (target instanceof HTMLElement && target.closest("input, dialog")) return;
      if (target instanceof HTMLButtonElement && event.key === " ") return;
      switch (event.key) {
        case " ":
          void playerCommand("cycle", ["pause"]);
          break;
        case "ArrowLeft":
          seek(-5);
          break;
        case "ArrowRight":
          seek(5);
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
        <button type="button" onClick={() => seek(-5)} aria-label="Back 5 seconds">
          −5 s
        </button>
        <button type="button" onClick={() => void playerCommand("cycle", ["pause"])}>
          {paused ? "Play" : "Pause"}
        </button>
        <button type="button" onClick={() => seek(5)} aria-label="Forward 5 seconds">
          +5 s
        </button>
        <button type="button" onClick={() => void playerCommand("stop")}>
          Stop
        </button>
        <button type="button" onClick={() => void toggleFullscreen()}>
          Fullscreen
        </button>
        <span className="player__info">
          {filename || "No file"} · {formatTime(position)} / {formatTime(duration)}
        </span>
        <span className="player__info">Last key: {lastKey || "none"}</span>
      </div>
      <Announcer message={announcement.message} id={announcement.id} />
    </section>
  );
}
