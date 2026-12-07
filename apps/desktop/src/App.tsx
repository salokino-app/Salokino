import { useEffect, useState } from "react";
import { getAppInfo, onUptime, type AppInfo } from "./api/app";
import { A11ySpike } from "./A11ySpike";
import { PlayerScreen } from "./player/PlayerScreen";
import { VideoList } from "./player/VideoList";
import { SourcesSettings } from "./settings/SourcesSettings";

function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [uptime, setUptime] = useState(0);
  const [settings, setSettings] = useState(false);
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

  if (playing) {
    return (
      <main className="app app--player" role="application" aria-label={info?.name ?? "Media centre"}>
        <PlayerScreen path={playing.path} title={playing.title} onBack={() => setPlaying(null)} />
      </main>
    );
  }

  if (settings) {
    return (
      <main className="app" role="application" aria-label={info?.name ?? "Media centre"}>
        <SourcesSettings onBack={() => setSettings(false)} />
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
      <button type="button" onClick={() => setSettings(true)}>
        Settings
      </button>
      <VideoList onPlay={(path, title) => setPlaying({ path, title })} />
    </main>
  );
}

export default App;
