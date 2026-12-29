import { useState } from 'react';
import { Announcer } from '../Announcer';
import type { Appearance } from '../theme/useTheme';

/** Theme of the active profile, applied at once. */
export function AppearanceSetting({ appearance }: { appearance: Appearance }) {
  const { view, warning, choose } = appearance;
  const [changes, setChanges] = useState(0);
  if (!view) return warning ? <p role="alert">{warning}</p> : null;
  const defaultName = view.themes.find(t => t.id === view.defaultId)?.name;
  const options = [
    { id: null, name: `Installation default (${defaultName})` },
    ...view.themes,
  ];
  return (
    <div role="group" aria-label="Theme" className="settings__themes">
      <h3>Theme</h3>
      {options.map(option => {
        const selected = view.preference === option.id;
        return (
          <button
            key={option.id ?? ''}
            type="button"
            data-nav-id={'theme-' + (option.id ?? 'default')}
            aria-pressed={selected}
            onClick={() =>
              void choose(option.id).then(() => setChanges(n => n + 1))
            }
          >
            {selected && <span aria-hidden="true">✓ </span>}
            {option.name}
          </button>
        );
      })}
      {warning && <p role="alert">{warning}</p>}
      <Announcer
        id={changes}
        message={changes && view.theme ? 'Theme: ' + view.theme.name : ''}
      />
    </div>
  );
}
