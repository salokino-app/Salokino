import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeAll, beforeEach, expect, it, vi } from 'vitest';
import * as api from '../api/secrets';
import { CredentialStorage } from './CredentialStorage';
import { SourceCredential } from './SourceCredential';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/secrets', async original => ({
  ...(await original<typeof api>()),
  secretsStatus: vi.fn(),
  vaultCreate: vi.fn(async () => {}),
  vaultUnlock: vi.fn(async () => {}),
  vaultLock: vi.fn(async () => {}),
  vaultReset: vi.fn(async () => {}),
  sourceSetCredential: vi.fn(async () => {}),
  sourceDeleteCredential: vi.fn(async () => {}),
}));

beforeAll(() => {
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
    this.open = false;
  };
});
beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(api.secretsStatus).mockResolvedValue({
    keyringAvailable: false,
    vault: 'locked',
  });
});

const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
const press = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));

it('shows a wrong password, then unlocks and announces it', async () => {
  vi.mocked(api.vaultUnlock).mockRejectedValueOnce({
    code: 'wrong_password',
    message: 'Wrong password.',
  });
  render(<CredentialStorage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Unlock vault' }));
  type('Vault password', 'nope');
  press('Unlock');
  expect(await screen.findByText('Wrong password.')).toBeInTheDocument();
  type('Vault password', 'password1');
  press('Unlock');
  expect(await screen.findByText('Vault unlocked.')).toBeInTheDocument();
  expect(api.vaultUnlock).toHaveBeenLastCalledWith('password1');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('creates a vault only when both passwords match', async () => {
  vi.mocked(api.secretsStatus).mockResolvedValue({
    keyringAvailable: false,
    vault: 'none',
  });
  render(<CredentialStorage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Create vault' }));
  type('Vault password', 'password1');
  type('Repeat the password', 'password2');
  press('Create');
  expect(
    await screen.findByText('The two passwords differ.'),
  ).toBeInTheDocument();
  expect(api.vaultCreate).not.toHaveBeenCalled();
});

it('closes a dialog on Back without changing anything', async () => {
  render(<CredentialStorage />);
  const opener = await screen.findByRole('button', { name: 'Delete vault' });
  opener.focus();
  fireEvent.click(opener);
  expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
  fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(opener).toHaveFocus();
  expect(api.vaultReset).not.toHaveBeenCalled();
});

it('replaces and deletes the login of a source', async () => {
  const source = {
    id: 3,
    name: 'NAS',
    path: '/nas',
    mediaCount: 0,
    lastScannedAt: null,
    scanning: false,
    hasCredential: true,
  };
  render(<SourceCredential source={source} onChanged={() => {}} />);
  press('Replace the login of NAS');
  type('User name', 'alex');
  type('Password', 'secret');
  press('Save');
  expect(await screen.findByText('Login of NAS replaced.')).toBeInTheDocument();
  expect(api.sourceSetCredential).toHaveBeenCalledWith(3, 'alex', 'secret', '');

  vi.mocked(api.sourceDeleteCredential).mockRejectedValueOnce({
    code: 'locked',
    message: 'The credential vault is locked.',
  });
  press('Delete the login of NAS');
  press('Delete');
  expect(
    await screen.findByText('The credential vault is locked.'),
  ).toBeInTheDocument();
});
