import { invoke } from '@tauri-apps/api/core';

/** A theme as validated by Rust (docs/architecture/themes.md). */
export interface Theme {
  id: string;
  name: string;
  colorScheme: 'dark' | 'light';
  colors: Record<string, string>;
  typography: {
    fontFamily: 'inter' | 'atkinson-hyperlegible' | 'system';
    bodyPx: number;
    secondaryPx: number;
    rowTitlePx: number;
    titlePx: number;
  };
  layout: { home: 'preview-rows' | 'grid'; navigation: 'top' | 'side' };
  focus: { ringPx: number; offsetPx: number; scale: number };
  motion: { focusMs: number };
}

export interface ThemeView {
  preference: string | null;
  theme: Theme | null;
  themes: { id: string; name: string }[];
  defaultId: string | null;
  warning: string | null;
}

export const libraryTheme = () => invoke<ThemeView>('library_theme');
export const librarySetTheme = (theme: string | null) =>
  invoke<ThemeView>('library_set_theme', { theme });
/** Admin only: the theme of profiles that have not chosen one. */
export const librarySetDefaultTheme = (theme: string) =>
  invoke<ThemeView>('library_set_default_theme', { theme });
