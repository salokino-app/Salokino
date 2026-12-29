import { useState } from 'react';
import { Announcer } from '../Announcer';
import type { Appearance } from '../theme/useTheme';

/** Admin choice of the theme of profiles without a preference. */
export function DefaultThemeSetting({
  appearance,
}: {
  appearance: Appearance;
}) {
  const { view, chooseDefault } = appearance;
  const [notice, setNotice] = useState({ id: 0, message: '' });
  if (!view) return null;
  return (
    <div
      role="group"
      aria-label="Installation default theme"
      className="settings__themes"
    >
      <h3>Installation default theme</h3>
      {view.themes.map(theme => {
        const selected = view.defaultId === theme.id;
        return (
          <button
            key={theme.id}
            type="button"
            data-nav-id={'default-theme-' + theme.id}
            aria-pressed={selected}
            onClick={() =>
              void chooseDefault(theme.id).then(() =>
                setNotice(previous => ({
                  id: previous.id + 1,
                  message: 'Default theme: ' + theme.name,
                })),
              )
            }
          >
            {selected && <span aria-hidden="true">✓ </span>}
            {theme.name}
          </button>
        );
      })}
      <Announcer {...notice} />
    </div>
  );
}
