import { invoke } from '@tauri-apps/api/core';

export interface AuthStatus {
  /** An admin session is open for the active profile. */
  signedIn: boolean;
  hasPin: boolean;
}

export const authStatus = () => invoke<AuthStatus>('auth_status');
export const authSignIn = (pin: string) =>
  invoke<void>('auth_sign_in', { pin });
export const authSignOut = () => invoke<void>('auth_sign_out');
/** Resolves with a new recovery code when you set your own admin PIN. */
export const authSetPin = (
  profileId: number,
  pin: string | null,
  currentPin: string | null = null,
) => invoke<string | null>('auth_set_pin', { profileId, pin, currentPin });
export const authRecover = (profileId: number, code: string, pin: string) =>
  invoke<string>('auth_recover', { profileId, code, pin });
