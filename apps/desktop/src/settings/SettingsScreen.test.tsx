import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { authSetPin, authSignIn, authSignOut, authStatus } from '../api/auth';
import type { Profile } from '../api/profiles';
import { setAutoplay } from '../api/watch';
import { SettingsScreen } from './SettingsScreen';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/auth', () => ({
  authStatus: vi.fn(),
  authSignIn: vi.fn(async () => {}),
  authSignOut: vi.fn(async () => {}),
  authSetPin: vi.fn(async () => null),
}));
vi.mock('../api/watch', () => ({
  watchState: vi.fn(async () => ({
    profileId: 1,
    autoplay: true,
    progress: [],
    continueWatching: [],
  })),
  setAutoplay: vi.fn(async () => {}),
  onWatchChanged: vi.fn(async () => () => {}),
}));
vi.mock('./SourcesSettings', () => ({
  SourcesSettings: () => <p>Sources section</p>,
}));
vi.mock('./ExtensionsSettings', () => ({ ExtensionsSettings: () => null }));
vi.mock('./ProfilesSettings', () => ({ ProfilesSettings: () => null }));
vi.mock('./CredentialStorage', () => ({ CredentialStorage: () => null }));
vi.mock('./RemoteSettings', () => ({ RemoteSettings: () => null }));

const admin: Profile = {
  id: 1,
  name: 'Alex',
  role: 'admin',
  kind: 'adult',
  isDisabled: false,
  hasPin: true,
};

const press = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));
const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(authStatus).mockResolvedValue({ signedIn: false, hasPin: true });
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

it('toggles the automatic next episode', async () => {
  render(<SettingsScreen onBack={() => {}} />);
  fireEvent.click(
    await screen.findByRole('button', {
      name: 'Play the next episode automatically · On',
    }),
  );
  expect(setAutoplay).toHaveBeenCalledWith(false);
});

it('shows admin sections only after the PIN, for one visit', async () => {
  const view = render(<SettingsScreen profile={admin} onBack={() => {}} />);
  expect(screen.queryByText('Sources section')).toBeNull();
  press('Unlock admin settings');
  type('PIN', '1234');
  vi.mocked(authStatus).mockResolvedValue({ signedIn: true, hasPin: true });
  press('Unlock');
  expect(await screen.findByText('Sources section')).toBeVisible();
  expect(authSignIn).toHaveBeenCalledWith('1234');
  view.unmount();
  expect(authSignOut).toHaveBeenCalled();
});

it('offers a viewer their PIN and no admin section', () => {
  render(
    <SettingsScreen profile={{ ...admin, role: 'viewer' }} onBack={() => {}} />,
  );
  expect(screen.queryByText('Admin settings')).toBeNull();
  press('Remove my PIN');
  type('Current PIN', '1234');
  press('Remove');
  expect(authSetPin).toHaveBeenCalledWith(1, null, '1234');
});

it('lets an unlocked admin change the default theme', async () => {
  vi.mocked(authStatus).mockResolvedValue({ signedIn: true, hasPin: true });
  const chooseDefault = vi.fn(async () => {});
  const appearance = {
    view: {
      preference: null,
      theme: null,
      themes: [
        { id: 'dark', name: 'Dark' },
        { id: 'light', name: 'Light' },
      ],
      defaultId: 'dark',
      warning: null,
    },
    warning: '',
    choose: vi.fn(async () => {}),
    chooseDefault,
  };
  render(
    <SettingsScreen
      profile={admin}
      appearance={appearance}
      onBack={() => {}}
    />,
  );
  const group = await screen.findByRole('group', {
    name: 'Installation default theme',
  });
  fireEvent.click(within(group).getByRole('button', { name: 'Light' }));
  expect(chooseDefault).toHaveBeenCalledWith('light');
});

it('credits TMDB', () => {
  render(<SettingsScreen onBack={() => {}} />);
  expect(
    screen.getByText(
      'This product uses the TMDB API but is not endorsed or certified by TMDB.',
    ),
  ).toBeVisible();
});
