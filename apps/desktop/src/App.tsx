import { useCallback, useEffect, useRef, useState } from "react";
import { getAppInfo, onUptime, type AppInfo } from "./api/app";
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
  const [playing, setPlaying] = useState<{ path: string; title: string } | null>(null);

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

  // This branch has no NavScreen yet. Native buttons handle Enter.
  useEffect(() => {
    if (playing) return;
    const onKey = (event: KeyboardEvent) => {
      const current = document.activeElement;
      const editing = current instanceof HTMLInputElement;
      if (settings && (["Escape", "BrowserBack", "GoBack"].includes(event.key) || (event.key === "Backspace" && !editing))) {
        event.preventDefault();
        leftSettings.current = true;
        setSettings(false);
        return;
      }
      if (!["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].includes(event.key)) return;
      if (editing && ["ArrowLeft", "ArrowRight"].includes(event.key)) return;
      const scope = document.querySelector("dialog[open]") ?? document.querySelector("main");
      const controls = Array.from(scope?.querySelectorAll<HTMLElement>("button:enabled, input:enabled") ?? [])
        .filter((element) => !element.closest("dialog:not([open])"));
      if (!controls.length) return;
      event.preventDefault();
      const index = controls.findIndex((element) => element === current);
      const forward = event.key === "ArrowDown" || event.key === "ArrowRight";
      const next = index < 0 ? (forward ? 0 : controls.length - 1) : index + (forward ? 1 : -1);
      controls[(next + controls.length) % controls.length].focus();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [playing, settings]);

  const closePlayer = useCallback(() => setPlaying(null), []);

  if (playing) {
    return (
      <main className="app app--player" role="application" aria-label={info?.name ?? "Media centre"}>
        <PlayerScreen path={playing.path} title={playing.title} onBack={closePlayer} />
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
      <VideoList onPlay={(path, title) => setPlaying({ path, title })} />
    </main>
  );
}

export default App;
