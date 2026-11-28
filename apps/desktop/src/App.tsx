import { useEffect, useState } from "react";
import { getAppInfo, onUptime, type AppInfo } from "./api/app";
import { A11ySpike } from "./A11ySpike";
import { PlayerSpike } from "./PlayerSpike";

function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [uptime, setUptime] = useState(0);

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
      <PlayerSpike />
    </main>
  );
}

export default App;
