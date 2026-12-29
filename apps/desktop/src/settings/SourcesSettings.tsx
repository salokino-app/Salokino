import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from 'react';
import { Announcer } from '../Announcer';
import { open } from '@tauri-apps/plugin-dialog';
import {
  libraryAddSource,
  libraryRemoveSource,
  libraryRescanSource,
  librarySources,
  onLibraryScan,
  type ScanEvent,
  type Source,
} from '../api/library';
import { AccessibilitySetting } from './AccessibilitySetting';
import { AppearanceSetting } from './AppearanceSetting';
import { AutoplaySetting } from './AutoplaySetting';
import type { AccessibilityPreferences } from '../theme/useAccessibility';
import type { Appearance } from '../theme/useTheme';

/** One line summarising a scan event, shown and announced to screen readers. */
export function describeScan(event: ScanEvent, name: string): string {
  if (event.state === 'error')
    return `${name}: scan failed, ${event.message ?? 'unknown error'}`;
  if (event.state === 'done' && event.report) {
    const { added, modified, removed, skipped, total } = event.report;
    const summary = `${name}: ${total} files, ${added} added, ${modified} modified, ${removed} removed`;
    return skipped > 0
      ? `${summary}. Partial scan: ${skipped} folders could not be read, so no file was removed`
      : summary;
  }
  return `${name}: scanning, ${event.scanned} files found`;
}

export function SourcesSettings({
  onBack,
  appearance,
  accessibility,
}: {
  onBack: () => void;
  appearance?: Appearance;
  accessibility?: AccessibilityPreferences;
}) {
  const [sources, setSources] = useState<Source[]>([]);
  const [name, setName] = useState('');
  const [path, setPath] = useState('');
  const [error, setError] = useState('');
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
    let active = true;
    const unlisten = onLibraryScan(event => {
      setScans(previous => ({ ...previous, [event.sourceId]: event }));
      if (event.state !== 'progress') refresh();
    });
    unlisten.then(() => {
      if (active) refresh();
    });
    return () => {
      active = false;
      unlisten.then(stop => stop());
    };
  }, [refresh]);

  const choose = async () => {
    try {
      const chosen = await open({
        directory: true,
        multiple: false,
        title: 'Choose a folder',
      });
      if (typeof chosen === 'string') {
        setPath(chosen);
        if (!name.trim())
          setName(chosen.split(/[\\/]/).filter(Boolean).pop() ?? '');
      }
    } catch (reason) {
      setError(String(reason));
    }
  };

  const add = (event: FormEvent) => {
    event.preventDefault();
    libraryAddSource(name, path)
      .then(() => {
        setName('');
        setPath('');
        setError('');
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
      <AutoplaySetting />
      {appearance && <AppearanceSetting appearance={appearance} />}
      {accessibility && <AccessibilitySetting preferences={accessibility} />}
      <form className="settings__form" onSubmit={add}>
        <label>
          Name
          <input
            value={name}
            onChange={event => setName(event.target.value)}
            required
          />
        </label>
        <button type="button" onClick={choose}>
          Choose folder
        </button>
        <span>{path || 'No folder chosen'}</span>
        <button type="submit" disabled={!path || !name.trim()}>
          Add source
        </button>
      </form>
      {error && (
        <Announcer
          id={0}
          role="alert"
          className="settings__error"
          message={error}
        />
      )}
      <ul className="settings__sources">
        {sources.map(source => {
          const scan = scans[source.id];
          const scanning = scan ? scan.state === 'progress' : source.scanning;
          return (
            <li key={source.id}>
              <strong>{source.name}</strong> {source.path} ({source.mediaCount}{' '}
              files)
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
                  <progress aria-label={`Scanning ${source.name}`} />{' '}
                  {scan
                    ? describeScan(scan, source.name)
                    : `${source.name}: scanning`}
                </p>
              )}
              {/* Always mounted and only filled at the end: progress is not announced. */}
              <Announcer
                id={source.id}
                className="settings__status"
                message={
                  scan && !scanning ? describeScan(scan, source.name) : ''
                }
              />
            </li>
          );
        })}
      </ul>
      {sources.length === 0 && (
        <p>No source yet. Choose a folder to start your library.</p>
      )}
      <p>
        Removing a source only removes it from the library; the files stay on
        the disk.
      </p>
      <p>
        This product uses the TMDB API but is not endorsed or certified by TMDB.
      </p>
    </section>
  );
}
