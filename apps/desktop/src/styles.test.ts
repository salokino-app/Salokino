import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = readFileSync('src/styles.css', 'utf8');
const browse = readFileSync('src/browse/browse.css', 'utf8');

/** Declarations of one rule, however the formatter lays out its selector. */
function declarations(source: string, selector: string): string {
  const rules = source
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .matchAll(/([^{}]+)\{([^{}]*)\}/g);
  for (const [, selectors, body] of rules)
    if (selectors?.trim().replace(/\s+/g, ' ') === selector) return body ?? '';
  throw new Error(`No CSS rule for ${selector}`);
}

describe('focus styles', () => {
  it('reserves the bold width so a focused tile does not shift its neighbours', () => {
    expect(css).toMatch(
      /\[data-nav-id\]\[data-label\]::after\s*{[^}]*attr\(data-label\)[^}]*font-weight: 700/,
    );
  });

  it('leaves room for the ring, its offset and the scale between tiles', () => {
    const gap = /gap: (\d+)px/.exec(declarations(css, '.a11y__menu'));
    expect(Number(gap?.[1])).toBeGreaterThanOrEqual(16);
    for (const selector of [
      '.browse nav, .filters',
      '.poster-row, .poster-grid',
    ]) {
      const rem = /gap: ([\d.]+)rem/.exec(declarations(browse, selector));
      expect(Number(rem?.[1]) * 16).toBeGreaterThanOrEqual(16);
    }
  });
});
