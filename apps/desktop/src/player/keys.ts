/** What a key does on the player screen. */
export type PlayerAction =
  | { type: 'toggle-pause' }
  | { type: 'seek'; seconds: number }
  | { type: 'back' }
  | { type: 'tracks' };

/** Short and long seek steps, in seconds (#29). */
export const SHORT_SEEK = 10;
export const LONG_SEEK = 60;

/**
 * Maps a key to a player action. Left and Right seek by 10 s, Up and Down by
 * 1 min; T opens the track menu; Back is Escape, Backspace or a remote's Back key.
 */
export function playerAction(key: string): PlayerAction | null {
  switch (key) {
    case ' ':
    case 'Enter':
    case 'MediaPlayPause':
      return { type: 'toggle-pause' };
    case 'ArrowLeft':
      return { type: 'seek', seconds: -SHORT_SEEK };
    case 'ArrowRight':
      return { type: 'seek', seconds: SHORT_SEEK };
    case 'ArrowDown':
      return { type: 'seek', seconds: -LONG_SEEK };
    case 'ArrowUp':
      return { type: 'seek', seconds: LONG_SEEK };
    case 't':
    case 'T':
      return { type: 'tracks' };
    case 'Escape':
    case 'Backspace':
    case 'BrowserBack':
    case 'GoBack':
      return { type: 'back' };
    default:
      return null;
  }
}

/** What a key does while the track menu is open. */
export type MenuAction =
  | { type: 'move'; step: 1 | -1 }
  | { type: 'select' }
  | { type: 'close' };

/** Maps a key to a track menu action: arrows move, Enter chooses, Back closes. */
export function menuAction(key: string): MenuAction | null {
  switch (key) {
    case 'ArrowDown':
      return { type: 'move', step: 1 };
    case 'ArrowUp':
      return { type: 'move', step: -1 };
    case 'Enter':
    case ' ':
      return { type: 'select' };
    case 'Escape':
    case 'Backspace':
    case 'BrowserBack':
    case 'GoBack':
    case 't':
    case 'T':
      return { type: 'close' };
    default:
      return null;
  }
}
