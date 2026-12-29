import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type Role = 'admin' | 'viewer';

export interface Profile {
  id: number;
  name: string;
  role: Role;
  kind: 'adult' | 'child';
  isDisabled: boolean;
  /** Opening the profile asks for a PIN. */
  hasPin: boolean;
  /** The restrictions of a kids profile. */
  parental?: { maxAgeRating: number; allowExplicit: boolean } | null;
}

export interface Profiles {
  profiles: Profile[];
  /** `null` until a profile is selected after launch. */
  activeId: number | null;
  /** Selected last, possibly before a restart. */
  lastActiveId: number | null;
  /** Kids profile whose parental PIN is needed to open another one. */
  exitFrom?: number | null;
}

export const profileList = () => invoke<Profiles>('profile_list');
export const profileSelect = (
  id: number,
  pin: string | null = null,
  exitPin: string | null = null,
) => invoke<void>('profile_select', { id, pin, exitPin });
/** An admin needs a PIN and gets a recovery code, returned only here. */
export const profileCreate = (
  name: string,
  role: Role,
  pin: string | null = null,
) =>
  invoke<{ profile: Profile; recoveryCode: string | null }>('profile_create', {
    name,
    role,
    pin,
  });
export const profileUpdate = (
  id: number,
  name: string,
  role: Role,
  disabled: boolean,
) => invoke<Profile>('profile_update', { id, name, role, disabled });
export const profileDelete = (id: number) =>
  invoke<void>('profile_delete', { id });
export const onProfileChanged = (refresh: () => void) =>
  listen('profile-changed', refresh);
