import type { SubtitleSettings, SubtitleStyle } from '../api/player';

/** How far one "earlier" or "later" moves the subtitles. */
export const DELAY_STEP_MS = 100;

const sizes: Record<SubtitleStyle['size'], string> = {
  small: 'Small',
  medium: 'Medium',
  large: 'Large',
  'extra-large': 'Extra large',
};
const colours: Record<SubtitleStyle['color'], string> = {
  white: 'White',
  yellow: 'Yellow',
  cyan: 'Cyan',
  green: 'Green',
};
const backgrounds: Record<SubtitleStyle['background'], string> = {
  none: 'None',
  shaded: 'Shaded',
  black: 'Black',
};

export type SubtitleAction =
  | 'size'
  | 'color'
  | 'background'
  | 'earlier'
  | 'later'
  | 'sync';

const next = <T extends string>(choices: Record<T, string>, current: T): T => {
  const keys = Object.keys(choices) as T[];
  return keys[(keys.indexOf(current) + 1) % keys.length] ?? current;
};

export function describeDelay(ms: number): string {
  if (ms === 0) return 'in sync';
  return `${(Math.abs(ms) / 1000).toFixed(1)} s ${ms > 0 ? 'later' : 'earlier'}`;
}

/** The entries of the menu: a choice moves to its next value on Enter. */
export function subtitleEntries(
  settings: SubtitleSettings,
): { action: SubtitleAction; label: string }[] {
  return [
    { action: 'size', label: `Size: ${sizes[settings.size]}` },
    { action: 'color', label: `Colour: ${colours[settings.color]}` },
    {
      action: 'background',
      label: `Background: ${backgrounds[settings.background]}`,
    },
    { action: 'earlier', label: 'Show subtitles 0.1 s earlier' },
    { action: 'later', label: 'Show subtitles 0.1 s later' },
    {
      action: 'sync',
      label: `Reset timing (now ${describeDelay(settings.delay_ms)})`,
    },
  ];
}

/** What an entry changes: either the saved style or the offset of the file. */
export function applyAction(
  settings: SubtitleSettings,
  action: SubtitleAction,
): { style: SubtitleStyle } | { delayMs: number } {
  const { delay_ms: delay, ...style } = settings;
  switch (action) {
    case 'size':
      return { style: { ...style, size: next(sizes, style.size) } };
    case 'color':
      return { style: { ...style, color: next(colours, style.color) } };
    case 'background':
      return {
        style: {
          ...style,
          background: next(backgrounds, style.background),
        },
      };
    case 'earlier':
      return { delayMs: delay - DELAY_STEP_MS };
    case 'later':
      return { delayMs: delay + DELAY_STEP_MS };
    case 'sync':
      return { delayMs: 0 };
  }
}

/** The sentence announced once a change is applied. */
export function describeChange(
  action: SubtitleAction,
  settings: SubtitleSettings,
): string {
  if (action === 'earlier' || action === 'later' || action === 'sync')
    return `Subtitles ${describeDelay(settings.delay_ms)}`;
  const entry = subtitleEntries(settings).find(e => e.action === action);
  return `Subtitle ${entry?.label.toLowerCase()}`;
}
