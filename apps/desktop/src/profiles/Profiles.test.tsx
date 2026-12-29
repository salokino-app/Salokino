import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { authRecover } from '../api/auth';
import * as api from '../api/profiles';
import type { Profile, Profiles } from '../api/profiles';
import { forgetFocus } from '../nav/focus';
import { Root } from '../Root';

let data: Profiles;
let changed: () => void = () => {};

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/profiles', () => ({
  profileList: vi.fn(async () => data),
  profileSelect: vi.fn(async (id: number) => {
    data = { ...data, activeId: id };
  }),
  profileCreate: vi.fn(async (name: string) => {
    const profile = { ...person(1, name), hasPin: true };
    data = { ...data, profiles: [profile] };
    return { profile, recoveryCode: 'ABCD-EFGH' };
  }),
  onProfileChanged: vi.fn(async (refresh: () => void) => {
    changed = refresh;
    return () => {};
  }),
}));
let mounts = 0;
vi.mock('../api/auth', () => ({
  authRecover: vi.fn(async () => 'NEW-CODE'),
}));
vi.mock('../App', async () => {
  const { useState } = await import('react');
  return {
    default: function Library(props: {
      profile: { name: string };
      onSwitchProfile: () => void;
    }) {
      // Stands for data read once per profile.
      const [owner] = useState(() => `${props.profile.name} ${++mounts}`);
      return (
        <button onClick={props.onSwitchProfile}>Library of {owner}</button>
      );
    },
  };
});

function person(id: number, name: string): Profile {
  return {
    id,
    name,
    role: 'viewer',
    kind: 'adult',
    isDisabled: false,
    hasPin: false,
  };
}

const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
const press = (name: string) =>
  fireEvent.click(screen.getByRole('button', { name }));

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
  vi.clearAllMocks();
  forgetFocus();
  mounts = 0;
  data = {
    profiles: [person(1, 'Alex'), person(2, 'Sam')],
    activeId: null,
    lastActiveId: 2,
  };
});

it('opens on the picker with the last profile focused', async () => {
  render(<Root />);
  expect(
    await screen.findByRole('heading', { name: "Who's watching?" }),
  ).toBeVisible();
  expect(screen.getByRole('button', { name: 'Sam' })).toHaveFocus();
  fireEvent.click(screen.getByRole('button', { name: 'Sam' }));
  expect(await screen.findByText('Library of Sam 1')).toBeVisible();
});

it('drops the previous library on a switch, and Back keeps it', async () => {
  render(<Root />);
  fireEvent.click(await screen.findByRole('button', { name: 'Alex' }));
  fireEvent.click(await screen.findByText('Library of Alex 1'));
  expect(screen.getByRole('button', { name: 'Alex in use' })).toHaveFocus();
  fireEvent.keyDown(document.activeElement!, { key: 'Escape' });
  expect(screen.getByText('Library of Alex 2')).toBeVisible();

  // A switch made elsewhere, such as from the phone.
  data = { ...data, activeId: 2 };
  await act(async () => changed());
  expect(screen.getByText('Library of Sam 3')).toBeVisible();
  expect(screen.queryByText(/Library of Alex/)).toBeNull();
});

it('creates the first profile and selects it', async () => {
  data = { profiles: [], activeId: null, lastActiveId: null };
  render(<Root />);
  fireEvent.change(await screen.findByLabelText('Profile name'), {
    target: { value: 'Alex' },
  });
  type('Admin PIN (4 digits)', '1234');
  type('Repeat the PIN', '1234');
  press('Create profile');
  expect(await screen.findByText(/ABCD-EFGH/)).toBeInTheDocument();
  expect(api.profileCreate).toHaveBeenCalledWith('Alex', 'admin', '1234');
  fireEvent.click(
    await screen.findByRole('button', { name: 'I wrote it down' }),
  );
  expect(await screen.findByText('Library of Alex 1')).toBeVisible();
  expect(api.profileSelect).toHaveBeenCalledTimes(1);
  expect(api.profileSelect).toHaveBeenCalledWith(1, '1234');
});

it('asks the PIN of a locked profile and recovers a forgotten one', async () => {
  data.profiles = [{ ...person(1, 'Alex'), role: 'admin', hasPin: true }];
  vi.mocked(api.profileSelect).mockRejectedValueOnce({
    code: 'pin_incorrect',
    message: 'Wrong PIN or code.',
  });
  render(<Root />);
  fireEvent.click(await screen.findByRole('button', { name: 'Alex PIN' }));
  type('PIN', '0000');
  press('Open');
  expect(await screen.findByText('Wrong PIN or code.')).toBeInTheDocument();

  press('Forgot the PIN?');
  type('Recovery code', 'ABCD');
  type('New PIN (4 digits)', '5678');
  type('Repeat the PIN', '5678');
  press('Set PIN');
  expect(await screen.findByText(/NEW-CODE/)).toBeInTheDocument();
  expect(authRecover).toHaveBeenCalledWith(1, 'ABCD', '5678');
  fireEvent.click(
    await screen.findByRole('button', { name: 'I wrote it down' }),
  );
  expect(await screen.findByText('Library of Alex 1')).toBeVisible();
});

it('reports a refused switch and stays on the picker', async () => {
  vi.mocked(api.profileSelect).mockRejectedValueOnce(
    'This profile is disabled.',
  );
  render(<Root />);
  fireEvent.click(await screen.findByRole('button', { name: 'Alex' }));
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'This profile is disabled.',
  );
});

it('asks the parental PIN to leave a kids profile', async () => {
  data.profiles = [person(1, 'Alex'), { ...person(2, 'Kim'), kind: 'child' }];
  data.exitFrom = 2;
  render(<Root />);
  fireEvent.click(await screen.findByRole('button', { name: 'Alex' }));
  expect(api.profileSelect).not.toHaveBeenCalled();
  type('Parental PIN', '2580');
  press('Open');
  expect(await screen.findByText('Library of Alex 1')).toBeVisible();
  expect(api.profileSelect).toHaveBeenCalledWith(1, null, '2580');
});
