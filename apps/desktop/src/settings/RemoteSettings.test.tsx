import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import {
  pairingClose,
  pairingOpen,
  remoteDevices,
  revokeDevice,
} from '../api/remote';
import { RemoteSettings } from './RemoteSettings';

vi.mock('../api/remote', () => ({
  remoteStatus: vi.fn(async () => ({
    name: 'salokino-0011.local',
    fingerprint: 'ab'.repeat(32),
    port: 8443,
    error: null,
  })),
  remoteDevices: vi.fn(),
  pairingOpen: vi.fn(async () => ({
    code: '041782',
    fingerprint: 'ab'.repeat(32),
    qr: { rows: ['10', '01'] },
    expiresInSeconds: 300,
  })),
  pairingClose: vi.fn(async () => {}),
  revokeDevice: vi.fn(async () => {}),
  onDevicesChanged: vi.fn(async () => () => {}),
}));

beforeEach(() => {
  vi.clearAllMocks();
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

it('shows the code, then closes the window with the dialog', async () => {
  vi.mocked(remoteDevices).mockResolvedValue([]);
  render(<RemoteSettings />);
  fireEvent.click(await screen.findByRole('button', { name: 'Pair a phone' }));
  expect(await screen.findByText('0 4 1 7 8 2')).toBeTruthy();
  expect(screen.getByRole('img', { name: 'Pairing QR code' })).toBeTruthy();
  expect(screen.getByText(/^ABAB ABAB/)).toBeTruthy();
  expect(pairingOpen).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole('button', { name: 'Close' }));
  expect(pairingClose).toHaveBeenCalled();
  expect(screen.queryByText('0 4 1 7 8 2')).toBeNull();
});

it('revokes a device after a confirmation', async () => {
  vi.mocked(remoteDevices).mockResolvedValue([
    {
      id: 4,
      name: 'Pixel 8',
      pairedAt: '2026-12-01T10:00:00Z',
      lastSeenAt: null,
    },
  ]);
  render(<RemoteSettings />);
  fireEvent.click(
    await screen.findByRole('button', { name: 'Revoke Pixel 8' }),
  );
  expect(revokeDevice).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole('button', { name: 'Revoke' }));
  await vi.waitFor(() => expect(revokeDevice).toHaveBeenCalledWith(4));
});
