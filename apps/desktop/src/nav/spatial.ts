/** Arrow directions of a remote control. */
export type Direction = 'up' | 'down' | 'left' | 'right';

/** Key names used by remotes and keyboards for each direction. */
export const ARROWS: Record<string, Direction> = {
  ArrowUp: 'up',
  ArrowDown: 'down',
  ArrowLeft: 'left',
  ArrowRight: 'right',
};

/** Keys that mean "go back" (Escape, Backspace and remote Back keys). */
export const BACK_KEYS = ['Escape', 'Backspace', 'BrowserBack', 'GoBack'];

interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

const centre = (box: Box) => ({
  x: (box.left + box.right) / 2,
  y: (box.top + box.bottom) / 2,
});

/** Weight of the sideways offset: staying in the row or column matters most. */
const CROSS_WEIGHT = 3;

/**
 * Picks the item to focus when moving from `from` in a direction, or null at
 * an edge. Works for rows and grids alike: a candidate must lie beyond the
 * current item in that direction, and the closest one wins, with a heavy
 * penalty for drifting off the row or column.
 *
 * `anchor` is the position on the cross axis (x for up/down, y for left/right)
 * to stay aligned with, like a TV that remembers the column across rows. It
 * defaults to the centre of `from`.
 */
export function findNext<T extends { rect: Box }>(
  from: Box,
  candidates: T[],
  direction: Direction,
  anchor?: number,
): T | null {
  const origin = centre(from);
  const horizontal = direction === 'left' || direction === 'right';
  const sign = direction === 'right' || direction === 'down' ? 1 : -1;
  let best: T | null = null;
  let bestScore = Infinity;
  for (const candidate of candidates) {
    const point = centre(candidate.rect);
    const along = (horizontal ? point.x - origin.x : point.y - origin.y) * sign;
    if (along <= 0) continue;
    const cross = anchor ?? (horizontal ? origin.y : origin.x);
    const across = Math.abs((horizontal ? point.y : point.x) - cross);
    score: {
      // Gap between the edges when the boxes do not touch, else the centre distance.
      const edge = horizontal
        ? sign > 0
          ? candidate.rect.left - from.right
          : from.left - candidate.rect.right
        : sign > 0
          ? candidate.rect.top - from.bottom
          : from.top - candidate.rect.bottom;
      const value = Math.max(edge, 0) || along;
      const total = value + across * CROSS_WEIGHT;
      if (total < bestScore) {
        best = candidate;
        bestScore = total;
      }
    }
  }
  return best;
}
