import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { openDialog } from './focus';

export type RemoteKey = 'up' | 'down' | 'left' | 'right' | 'enter' | 'back';

const KEYS: Record<RemoteKey, string> = {
  up: 'ArrowUp',
  down: 'ArrowDown',
  left: 'ArrowLeft',
  right: 'ArrowRight',
  enter: 'Enter',
  back: 'Escape',
};

/** What a browser would click on a real Enter, but not on a synthetic one. */
const CLICKABLE =
  'button, a[href], summary, input[type=checkbox], input[type=radio]';

/**
 * Acts on a key of the phone remote as on one of the TV's own: the screens
 * handle the same `keydown`, then what the browser would do by itself is done
 * here. A phone press is never a repeat.
 */
export function pressRemoteKey(key: RemoteKey) {
  const dialog = openDialog();
  const active = document.activeElement;
  // A dialog owns the keys, wherever the focus was left.
  const target =
    dialog && !dialog.contains(active) ? dialog : (active ?? document.body);
  const event = new KeyboardEvent('keydown', {
    key: KEYS[key],
    bubbles: true,
    cancelable: true,
  });
  if (!target.dispatchEvent(event)) return;
  if (key === 'enter') {
    if (target instanceof HTMLSelectElement) {
      // A synthetic key cannot open the list: step through the options.
      target.selectedIndex = (target.selectedIndex + 1) % target.options.length;
      target.dispatchEvent(new Event('change', { bubbles: true }));
    } else if (target instanceof HTMLElement && target.matches(CLICKABLE)) {
      target.click();
    }
  } else if (key === 'back') {
    dialog?.close();
  }
}

/** Follows the keys sent by paired phones, answering each once handled. */
export function onRemoteKeys() {
  return listen<{ id: number; key: RemoteKey }>('remote-key', event => {
    try {
      pressRemoteKey(event.payload.key);
    } finally {
      void invoke('remote_key_handled', { id: event.payload.id });
    }
  });
}
