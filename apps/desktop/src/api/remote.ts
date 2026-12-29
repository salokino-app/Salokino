import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface RemoteStatus {
  /** `null` when the server could not start. */
  name: string | null;
  fingerprint: string | null;
  port: number | null;
  error: string | null;
}

export interface PairingWindow {
  code: string;
  fingerprint: string;
  /** Rows of dark (`1`) and light (`0`) modules. */
  qr: { rows: string[] };
  expiresInSeconds: number;
}

export interface Device {
  id: number;
  name: string;
  pairedAt: string;
  lastSeenAt: string | null;
}

export const remoteStatus = () => invoke<RemoteStatus>('remote_status');
export const pairingOpen = () => invoke<PairingWindow>('remote_pairing_open');
export const pairingClose = () => invoke<void>('remote_pairing_close');
export const remoteDevices = () => invoke<Device[]>('remote_devices');
export const revokeDevice = (id: number) =>
  invoke<void>('remote_device_revoke', { id });
export const onDevicesChanged = (refresh: () => void) =>
  listen('remote-devices-changed', refresh);
