import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = readFileSync('src/styles.css', 'utf8');
const browse = readFileSync('src/browse/browse.css', 'utf8');

describe('focus styles', () => {
  it('reserves the bold width so a focused tile does not shift its neighbours', () => {
    expect(css).toMatch(
      /\[data-nav-id\]\[data-label\]::after\s*{[^}]*attr\(data-label\)[^}]*font-weight: 700/,
    );
  });

  it('leaves room for the ring, its offset and the scale between tiles', () => {
    const block = css.slice(css.indexOf('.a11y__menu {'));
    const gap = /gap: (\d+)px/.exec(block.slice(0, block.indexOf('}')));
    expect(Number(gap?.[1])).toBeGreaterThanOrEqual(16);
    for (const selector of [
      '.browse nav, .filters {',
      '.poster-row, .poster-grid {',
    ]) {
      const rule = browse.slice(browse.indexOf(selector));
      const rem = /gap: ([\d.]+)rem/.exec(rule.slice(0, rule.indexOf('}')));
      expect(Number(rem?.[1]) * 16).toBeGreaterThanOrEqual(16);
    }
  });
});
