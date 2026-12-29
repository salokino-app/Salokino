import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { Announcer } from '../Announcer';
import {
  extensionArtwork,
  extensionWidgetAction,
  extensionWidgets,
  onExtensionsChanged,
  onWidgetsChanged,
  type TileBody,
  type Widget,
} from '../api/extensions';
import { errorMessage } from '../api/secrets';

function clock(ms: number) {
  const seconds = Math.ceil(ms / 1000);
  const hours = Math.floor(seconds / 3600);
  const rest = [Math.floor(seconds / 60) % 60, seconds % 60].map(n =>
    String(n).padStart(2, '0'),
  );
  return hours > 0 ? `${hours}:${rest.join(':')}` : rest.join(':');
}

/** Counted down here; the host asks the tile again when the timer fires. */
function Countdown({ ms }: { ms: number }) {
  const [left, setLeft] = useState(ms);
  useEffect(() => {
    const end = Date.now() + ms;
    const timer = setInterval(
      () => setLeft(Math.max(0, end - Date.now())),
      1000,
    );
    return () => clearInterval(timer);
  }, [ms]);
  // Not a live region: every second would be spoken.
  return <span role="timer">{clock(left)}</span>;
}

/** A picture of a tile, downloaded by Rust under the extension's grants. */
export function Picture({
  id,
  url,
  alt,
}: {
  id: string;
  url: string;
  alt: string;
}) {
  const [source, setSource] = useState('');
  useEffect(() => {
    let object = '';
    let mounted = true;
    extensionArtwork(id, url)
      .then(bytes => {
        if (!mounted) return;
        object = URL.createObjectURL(new Blob([bytes]));
        setSource(object);
      })
      .catch(() => {});
    return () => {
      mounted = false;
      if (object) URL.revokeObjectURL(object);
    };
  }, [id, url]);
  return source ? <img src={source} alt={alt} /> : <p>{alt}</p>;
}

function Body({ id, body }: { id: string; body: TileBody }) {
  switch (body.kind) {
    case 'text':
      return <p>{body.text}</p>;
    case 'value':
      return (
        <p>
          {body.label}: <strong>{body.value}</strong>
        </p>
      );
    case 'list':
      return (
        <ul>
          {body.items.map((item, index) => (
            <li key={index}>{item}</li>
          ))}
        </ul>
      );
    case 'image':
      return <Picture id={id} url={body.url} alt={body.alt} />;
    case 'countdown':
      return (
        <p>
          {body.label}: <Countdown ms={body.remaining_ms} />
        </p>
      );
  }
}

/** What a screen reader says of a tile after one of its actions. */
function spoken(widget: Widget): string {
  if (!widget.tile) return widget.error ?? '';
  const { title, body } = widget.tile;
  const text =
    body.kind === 'text'
      ? body.text
      : body.kind === 'value'
        ? `${body.label}: ${body.value}`
        : body.kind === 'countdown'
          ? `${body.label}: ${clock(body.remaining_ms)}`
          : body.kind === 'image'
            ? body.alt
            : body.items.join(', ');
  return `${title}. ${text}`;
}

/** The home tiles of the extensions, drawn with the application's components. */
export function Widgets() {
  const [widgets, setWidgets] = useState<Widget[]>([]);
  // Each load mounts the countdowns anew.
  const [version, setVersion] = useState(0);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(previous => ({ id: previous.id + 1, message }));

  // An action usually replaces the buttons, the focused one included: the focus
  // stays on the tile rather than falling back to another part of the screen.
  const acted = useRef<string | null>(null);
  useLayoutEffect(() => {
    const id = acted.current;
    if (id === null || document.activeElement !== document.body) return;
    acted.current = null;
    document
      .querySelector<HTMLElement>(`[data-nav-id^="widget-${id}-"]`)
      ?.focus();
  });

  const refresh = useCallback(() => {
    extensionWidgets()
      .then(next => {
        setWidgets(Array.isArray(next) ? next : []);
        setVersion(n => n + 1);
      })
      .catch(console.error);
  }, []);
  useEffect(() => {
    const listeners = [onWidgetsChanged(refresh), onExtensionsChanged(refresh)];
    refresh();
    return () => {
      listeners.forEach(listener => {
        void listener.then(stop => stop()).catch(() => {});
      });
    };
  }, [refresh]);

  const act = (id: string, action: string) => {
    acted.current = id;
    extensionWidgetAction(id, action)
      .then(next => {
        setWidgets(all => all.map(w => (w.id === id ? next : w)));
        setVersion(n => n + 1);
        announce(spoken(next));
      })
      .catch((reason: unknown) => announce(errorMessage(reason)));
  };

  return (
    <>
      {widgets.length > 0 && (
        <section className="widgets" aria-label="Extension widgets">
          {widgets.map(widget => (
            <article key={widget.id} aria-label={widget.name}>
              <h2>{widget.tile?.title ?? widget.name}</h2>
              {widget.tile && (
                <Body key={version} id={widget.id} body={widget.tile.body} />
              )}
              {widget.error && <p role="alert">{widget.error}</p>}
              {widget.tile?.actions.map(action => (
                <button
                  key={action.id}
                  type="button"
                  data-nav-id={`widget-${widget.id}-${action.id}`}
                  onClick={() => act(widget.id, action.id)}
                >
                  {action.label}
                </button>
              ))}
            </article>
          ))}
        </section>
      )}
      <Announcer {...notice} />
    </>
  );
}
