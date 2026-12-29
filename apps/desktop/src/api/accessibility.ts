import { invoke } from '@tauri-apps/api/core';

export interface Accessibility {
  textScale: 100 | 115 | 130 | 150;
  reduceMotion: boolean;
}

export const libraryAccessibility = () =>
  invoke<Accessibility>('library_accessibility');
export const librarySetAccessibility = (value: Accessibility) =>
  invoke<Accessibility>('library_set_accessibility', { value });
