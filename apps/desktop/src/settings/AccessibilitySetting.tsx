import { useState } from 'react';
import { Announcer } from '../Announcer';
import type { AccessibilityPreferences } from '../theme/useAccessibility';

const sizes = [100, 115, 130, 150] as const;

/** Text size and motion of the active profile, applied at once. */
export function AccessibilitySetting({
  preferences,
}: {
  preferences: AccessibilityPreferences;
}) {
  const { value, error, save } = preferences;
  const [announcement, setAnnouncement] = useState({ message: '', id: 0 });
  const alert = error && (
    <p role="alert">Error: the text and motion settings failed. {error}</p>
  );
  if (!value) return alert || null;
  const announce = (message: string) =>
    setAnnouncement(previous => ({ message, id: previous.id + 1 }));
  const systemReduces = window.matchMedia?.(
    '(prefers-reduced-motion: reduce)',
  ).matches;
  return (
    <div role="group" aria-label="Text and motion" className="settings__themes">
      <h3>Text and motion</h3>
      {sizes.map(size => (
        <button
          key={size}
          type="button"
          data-nav-id={'text-' + size}
          aria-pressed={value.textScale === size}
          onClick={() =>
            void save({ ...value, textScale: size }).then(() =>
              announce(`Text size ${size} %`),
            )
          }
        >
          {value.textScale === size && <span aria-hidden="true">✓ </span>}
          Text {size} %
        </button>
      ))}
      <button
        type="button"
        data-nav-id="reduce-motion"
        aria-pressed={value.reduceMotion}
        onClick={() =>
          void save({ ...value, reduceMotion: !value.reduceMotion }).then(() =>
            announce(
              value.reduceMotion ? 'Reduce motion off' : 'Reduce motion on',
            ),
          )
        }
      >
        Reduce motion · {value.reduceMotion ? 'On' : 'Off'}
      </button>
      {systemReduces && <p>Your system already asks to reduce motion.</p>}
      {alert}
      <Announcer id={announcement.id} message={announcement.message} />
    </div>
  );
}
