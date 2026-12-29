import { invoke } from '@tauri-apps/api/core';

export interface SecretsStatus {
  keyringAvailable: boolean;
  vault: 'none' | 'locked' | 'unlocked';
}

/** What the credential commands reject with. */
export interface SecretError {
  code: string;
  message: string;
}

export const errorMessage = (reason: unknown) =>
  (reason as Partial<SecretError> | null)?.message ?? String(reason);

export const secretsStatus = () => invoke<SecretsStatus>('secrets_status');
export const vaultCreate = (password: string) =>
  invoke<void>('vault_create', { password });
export const vaultUnlock = (password: string) =>
  invoke<void>('vault_unlock', { password });
export const vaultLock = () => invoke<void>('vault_lock');
export const vaultReset = () => invoke<void>('vault_reset');

export const sourceSetCredential = (
  sourceId: number,
  username: string,
  password: string,
  domain: string,
) =>
  invoke<void>('source_set_credential', {
    sourceId,
    username,
    password,
    domain,
  });
export const sourceDeleteCredential = (sourceId: number) =>
  invoke<void>('source_delete_credential', { sourceId });
