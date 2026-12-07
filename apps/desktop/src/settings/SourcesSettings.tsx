import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  libraryAddSource,
  libraryRemoveSource,
  libraryRescanSource,
  librarySources,
  onLibraryScan,
  type ScanEvent,
  type Source,
} from "../api/library";

/** One line summarising a scan event, shown and announced to screen readers. */
export function describeScan(event: ScanEvent, name: string): string {
  if (event.state === "error") return `${name}: scan failed, ${event.message ?? "unknown error"}`;
  if (event.state === "done" && event.report) {
    const { added, modified, removed, skipped, total } = event.report;
    const summary = `${name}: ${total} files, ${added} added, ${modified} modified, ${removed} removed`;
    return skipped > 0
      ? `${summary}. Partial scan: ${skipped} folders could not be read, so no file was removed`
      : summary;
  }
  return `${name}: scanning, ${event.scanned} files found`;
}

/**
 * Settings screen to manage the library sources. Everything is a native
 * control, so Tab, Enter and Space are enough to add, rescan and remove one.
 */
export function SourcesSettings({ onBack }: { onBack: () => void }) {
  const [sources, setSources] = useState<Source[]>([]);
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [error, setError] = useState("");
  const [scans, setScans] = useState<Record<number, ScanEvent>>({});
  const heading = useRef<HTMLHeadingElement>(null);

  // The screen replaced the one holding the focus: announce it by focusing its title.
  useEffect(() => heading.current?.focus(), []);

  const refresh = useCallback(() => {
    librarySources()
      .then(setSources)
      .catch((reason: unknown) => setError(String(reason)));
  }, []);

  useEffect(() => {
    refresh();
    const unlisten = onLibraryScan((event) => {
      setScans((previous) => ({ ...previous, [event.sourceId]: event }));
      if (event.state !== "progress") refresh();
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [refresh]);

  const choose = async () => {
    try {
      const chosen = await open({ directory: true, multiple: false, title: "Choose a folder" });
      if (typeof chosen === "string") {
        setPath(chosen);
        if (!name.trim()) setName(chosen.split(/[\\/]/).filter(Boolean).pop() ?? "");
      }
    } catch (reason) {
      setError(String(reason));
    }
  };

  const add = (event: FormEvent) => {
    event.preventDefault();
    libraryAddSource(name, path)
      .then(() => {
        setName("");
        setPath("");
        setError("");
        refresh();
      })
      .catch((reason: unknown) => setError(String(reason)));
  };

  const run = (action: Promise<void>) =>
    action.then(refresh).catch((reason: unknown) => setError(String(reason)));

  return (
    <section className="settings" aria-label="Sources settings">
      <h2 ref={heading} tabIndex={-1}>
        Sources
      </h2>
      <button type="button" onClick={onBack}>
        Back
      </button>
      <form className="settings__form" onSubmit={add}>
        <label>
          Name
          <input value={name} onChange={(event) => setName(event.target.value)} required />
        </label>
        <button type="button" onClick={choose}>
          Choose folder
        </button>
        <span>{path || "No folder chosen"}</span>
        <button type="submit" disabled={!path || !name.trim()}>
          Add source
        </button>
      </form>
      {error && (
        <p role="alert" className="settings__error">
          {error}
        </p>
      )}
      <ul className="settings__sources">
        {sources.map((source) => {
          const scan = scans[source.id];
          const scanning = scan ? scan.state === "progress" : source.scanning;
          return (
            <li key={source.id}>
              <strong>{source.name}</strong> {source.path} ({source.mediaCount} files)
              <button
                type="button"
                disabled={scanning}
                aria-label={`Rescan ${source.name}`}
                onClick={() => run(libraryRescanSource(source.id))}
              >
                Rescan
              </button>
              <button
                type="button"
                disabled={scanning}
                aria-label={`Remove ${source.name} from the library`}
                onClick={() => run(libraryRemoveSource(source.id))}
              >
                Remove
              </button>
              {scanning && (
                <p>
                  <progress aria-label={`Scanning ${source.name}`} />{" "}
                  {scan ? describeScan(scan, source.name) : `${source.name}: scanning`}
                </p>
              )}
              {/* Always mounted and only filled at the end: progress is not announced. */}
              <p role="status">{scan && !scanning ? describeScan(scan, source.name) : ""}</p>
            </li>
          );
        })}
      </ul>
      {sources.length === 0 && <p>No source yet. Choose a folder to start your library.</p>}
      <p>Removing a source only removes it from the library; the files stay on the disk.</p>
    </section>
  );
}
