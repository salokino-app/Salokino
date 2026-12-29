import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type Role = 'admin' | 'viewer';

export interface Profile {
  id: number;
  name: string;
  role: Role;
  kind: 'adult' | 'child';
  isDisabled: boolean;
}

export interface Profiles {
  profiles: Profile[];
  /** `null` until a profile is selected after launch. */
  activeId: number | null;
  /** Selected last, possibly before a restart. */
  lastActiveId: number | null;
}

export const profileList = () => invoke<Profiles>('profile_list');
export const profileSelect = (id: number) =>
  invoke<void>('profile_select', { id });
export const profileCreate = (name: string, role: Role) =>
  invoke<Profile>('profile_create', { name, role });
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
