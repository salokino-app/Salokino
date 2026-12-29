import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { open } from '@tauri-apps/plugin-dialog';
import { beforeEach, expect, it, vi } from 'vitest';
import {
  extensionInspectFile,
  extensionInstall,
  extensionList,
  extensionSetEnabled,
  extensionUninstall,
  type Installed,
} from '../api/extensions';
import { ExtensionsSettings } from './ExtensionsSettings';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('../api/extensions', () => ({
  extensionList: vi.fn(),
  extensionInspectFile: vi.fn(),
  extensionInstall: vi.fn(async () => 'Updated Timer to 2.0.0.'),
  extensionSetEnabled: vi.fn(async () => 'Disabled Timer.'),
  extensionUninstall: vi.fn(async () => 'Uninstalled Timer.'),
  onExtensionsChanged: vi.fn(async () => () => {}),
}));

const timer: Installed = {
  id: 'org.example.timer',
  name: 'Timer',
  version: '1.0.0',
  description: 'Stops playback.',
  enabled: true,
  disabledReason: null,
  permissions: ['ui.home-widget'],
  settings: [],
  problem: null,
};

const press = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(extensionList).mockResolvedValue([timer]);
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

it('shows the permissions of an update and installs only once allowed', async () => {
  vi.mocked(open).mockResolvedValue('/tmp/timer.zip');
  vi.mocked(extensionInspectFile).mockResolvedValue({
    sha256: 'abc',
    id: timer.id,
    name: 'Timer',
    version: '2.0.0',
    author: 'A',
    description: 'Stops playback.',
    permissions: ['ui.home-widget', 'playback.control'],
    newPermissions: ['playback.control'],
    installedVersion: '1.0.0',
  });
  render(<ExtensionsSettings />);
  press('Install from a file');
  const added = await screen.findByText('New: Pause, resume and stop playback');
  // The dialog opens in an effect, just after its content is mounted.
  await waitFor(() => expect(added).toBeVisible());
  expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
  expect(extensionInstall).not.toHaveBeenCalled();
  press('Allow and install');
  await waitFor(() =>
    expect(extensionInstall).toHaveBeenCalledWith('abc', [
      'ui.home-widget',
      'playback.control',
    ]),
  );
  expect(
    await screen.findByText('Updated Timer to 2.0.0.'),
  ).toBeInTheDocument();
});

it('disables and uninstalls after a confirmation', async () => {
  render(<ExtensionsSettings />);
  press(
    (await screen.findByRole('button', { name: 'Disable Timer' })).getAttribute(
      'aria-label',
    )!,
  );
  expect(extensionSetEnabled).toHaveBeenCalledWith(timer.id, false);
  press('Uninstall Timer');
  expect(extensionUninstall).not.toHaveBeenCalled();
  press('Uninstall');
  await waitFor(() =>
    expect(extensionUninstall).toHaveBeenCalledWith(timer.id),
  );
});

it('shows why a package was refused', async () => {
  vi.mocked(open).mockResolvedValue('/tmp/bad.zip');
  vi.mocked(extensionInspectFile).mockRejectedValue('Couldn’t install this.');
  render(<ExtensionsSettings />);
  press('Install from a file');
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Couldn’t install this.',
  );
});
