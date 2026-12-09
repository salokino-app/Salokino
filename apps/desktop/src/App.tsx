import { useCallback, useEffect, useRef, useState } from "react";
import { getAppInfo, onUptime, type AppInfo } from "./api/app";
import { onPlayerState, playerSnapshot } from "./api/player";
import { titleFromPath } from "./player/format";
import { Announcer } from "./Announcer";
import { A11ySpike } from "./A11ySpike";
import { PlayerScreen } from "./player/PlayerScreen";
import { VideoList } from "./player/VideoList";
import { SourcesSettings } from "./settings/SourcesSettings";

function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [uptime, setUptime] = useState(0);
  const [settings, setSettings] = useState(false);
  const settingsButton = useRef<HTMLButtonElement>(null);
  const leftSettings = useRef(false);
  const [playing, setPlaying] = useState<{ path: string; title: string; fromStart?: boolean; attached?: boolean } | null>(null);

  useEffect(() => {
    getAppInfo()
      .then((appInfo) => {
        setInfo(appInfo);
        document.title = appInfo.name;
      })
      .catch((error: unknown) => console.error("get_app_info failed", error));

    const unlisten = onUptime(setUptime);
    return () => {
      unlisten.then((stop) => stop());
    };
  }, []);

  // Back from the settings: the button that opened them is mounted again.
  useEffect(() => {
    if (!settings && leftSettings.current) {
      leftSettings.current = false;
      settingsButton.current?.focus();
    }
  }, [settings]);

  const [notice, setNotice] = useState("");
  const closePlayer = useCallback((message = "") => {
    setNotice(message);
    setPlaying(null);
  }, []);

  // A load from another controller (or the launch fixture) already owns a Rust session.
  useEffect(() => {
    let mounted = true;
    let revision = 0;
    const attach = (path: string) => {
      if (mounted) setPlaying((current) => current ?? { path, title: titleFromPath(path), attached: true });
    };
    const listener = onPlayerState((state) => {
      if (state.name === "playing-item") {
        revision++;
        attach(state.value);
      } else if (state.name === "returned" || (state.name === "idle" && state.value)) {
        revision++;
      }
    });
    void listener.then(async () => {
      const request = revision;
      const snapshot = await playerSnapshot();
      if (request === revision) {
        const item = snapshot.find((state) => state.name === "playing-item");
        if (item?.name === "playing-item") attach(item.value);
      }
    }).catch(() => {});
    return () => {
      mounted = false;
      void listener.then((stop) => stop()).catch(() => {});
    };
  }, []);

  // This branch predates NavScreen. Keep all home actions reachable by remote.
  useEffect(() => {
    if (settings || playing) return;
    const move = (event: KeyboardEvent) => {
      if (event.altKey || event.ctrlKey || event.metaKey || document.querySelector("dialog[open]")) return;
      if (!["ArrowDown", "ArrowRight", "ArrowUp", "ArrowLeft"].includes(event.key)) return;
      const buttons = Array.from(document.querySelectorAll<HTMLButtonElement>("main button:not(:disabled)"))
        .filter((button) => !button.closest("dialog"));
      const index = buttons.findIndex((button) => button === document.activeElement);
      const step = ["ArrowDown", "ArrowRight"].includes(event.key) ? 1 : -1;
      buttons[Math.max(0, Math.min(index + step, buttons.length - 1))]?.focus();
      event.preventDefault();
    };
    window.addEventListener("keydown", move);
    return () => window.removeEventListener("keydown", move);
  }, [playing, settings]);

  if (playing) {
    return (
      <main className="app app--player" role="application" aria-label={info?.name ?? "Media centre"}>
        <PlayerScreen path={playing.path} title={playing.title} fromStart={playing.fromStart} attached={playing.attached} onBack={closePlayer} />
      </main>
    );
  }

  if (settings) {
    return (
      <main className="app" role="application" aria-label={info?.name ?? "Media centre"}>
        <SourcesSettings
          onBack={() => {
            leftSettings.current = true;
            setSettings(false);
          }}
        />
      </main>
    );
  }

  return (
    // role="application": screen readers send every key to the app instead of
    // using them for page navigation (browse mode), see ADR-019.
    <main className="app" role="application" aria-label={info?.name ?? "Media centre"}>
      <h1>Hello World</h1>
      {info && (
        <p>
          {info.name} {info.version}
        </p>
      )}
      <p>Running for {uptime} s</p>
      <A11ySpike />
      <button ref={settingsButton} type="button" onClick={() => setSettings(true)}>
        Settings
      </button>
      <Announcer message={notice} id={0} className="videos__info" />
      <VideoList onPlay={(path, title, fromStart) => setPlaying({ path, title, fromStart })} />
    </main>
  );
}

export default App;
