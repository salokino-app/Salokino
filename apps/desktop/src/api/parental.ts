import { invoke } from '@tauri-apps/api/core';

export const AGE_LEVELS = [0, 7, 12, 16, 18];

export const ageLabel = (age: number) => (age === 0 ? 'All ages' : `${age}+`);

/** Makes a viewer a kids profile; the parental PIN is kept when `pin` is `null`. */
export const parentalSet = (
  profileId: number,
  maxAgeRating: number,
  allowExplicit: boolean,
  pin: string | null,
) =>
  invoke<void>('parental_set', {
    profileId,
    maxAgeRating,
    allowExplicit,
    pin,
  });
export const parentalRemove = (profileId: number) =>
  invoke<void>('parental_remove', { profileId });
