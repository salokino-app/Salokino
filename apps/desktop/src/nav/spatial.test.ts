import { describe, expect, it } from 'vitest';
import { findNext } from './spatial';

const box = (col: number, row: number) => ({
  left: col * 100,
  right: col * 100 + 80,
  top: row * 100,
  bottom: row * 100 + 80,
});
const item = (name: string, col: number, row: number) => ({
  name,
  rect: box(col, row),
});

describe('findNext', () => {
  const grid = [
    item('a', 0, 0),
    item('b', 1, 0),
    item('c', 2, 0),
    item('d', 0, 1),
    item('e', 1, 1),
  ];

  it('moves along a row', () => {
    expect(findNext(box(0, 0), grid, 'right')?.name).toBe('b');
    expect(findNext(box(2, 0), grid, 'left')?.name).toBe('b');
  });

  it('moves between rows and keeps the column', () => {
    expect(findNext(box(1, 0), grid, 'down')?.name).toBe('e');
    expect(findNext(box(1, 1), grid, 'up')?.name).toBe('b');
  });

  it('lands on the closest item when the next row is shorter', () => {
    expect(findNext(box(2, 0), grid, 'down')?.name).toBe('e');
  });

  it('stays aligned with the anchor column', () => {
    // Coming back up from the shorter row returns to the starting column.
    expect(findNext(box(1, 1), grid, 'up', box(2, 0).left + 40)?.name).toBe(
      'c',
    );
  });

  it('returns null at an edge', () => {
    expect(findNext(box(0, 0), grid, 'left')).toBeNull();
    expect(findNext(box(0, 1), grid, 'down')).toBeNull();
  });
});
