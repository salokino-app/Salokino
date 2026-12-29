import type { Theme } from '../api/theme';

const fonts = {
  inter: "'Inter', system-ui, sans-serif",
  'atkinson-hyperlegible': "'Atkinson Hyperlegible', system-ui, sans-serif",
  system: 'system-ui, sans-serif',
};

/** Theme sizes are given for a screen this wide. */
const REFERENCE_WIDTH = 1920;

/**
 * Sets the CSS variables of a validated theme. The defaults in styles.css stay
 * in use for anything a missing theme does not set.
 */
export function applyTheme(theme: Theme, root = document.documentElement) {
  const { typography, focus, motion } = theme;
  const set = (name: string, value: string) =>
    root.style.setProperty(name, value);
  for (const [role, colour] of Object.entries(theme.colors))
    set(
      '--color-' + role.replace(/[A-Z]/g, c => '-' + c.toLowerCase()),
      colour,
    );
  set('--font', fonts[typography.fontFamily]);
  // Follows the window, and never gets too small to read in a small one.
  set(
    '--body-size',
    `clamp(${typography.bodyPx * 0.75}px, ${(typography.bodyPx * 100) / REFERENCE_WIDTH}vw, ${typography.bodyPx * 1.5}px)`,
  );
  // Relative to the body size, so they scale with it.
  const em = (px: number) => `${px / typography.bodyPx}em`;
  set('--secondary-size', em(typography.secondaryPx));
  set('--row-title-size', em(typography.rowTitlePx));
  set('--title-size', em(typography.titlePx));
  set('--focus-ring', `${focus.ringPx}px`);
  set('--focus-offset', `${focus.offsetPx}px`);
  set('--focus-scale', String(focus.scale));
  set('--focus-time', `${motion.focusMs}ms`);
  set('color-scheme', theme.colorScheme);
}
