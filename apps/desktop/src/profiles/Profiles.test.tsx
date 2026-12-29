import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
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
    const created = person(1, name);
    data = { ...data, profiles: [created] };
    return created;
  }),
  onProfileChanged: vi.fn(async (refresh: () => void) => {
    changed = refresh;
    return () => {};
  }),
}));
let mounts = 0;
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
  return { id, name, role: 'viewer', kind: 'adult', isDisabled: false };
}

beforeEach(() => {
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
  fireEvent.click(screen.getByRole('button', { name: 'Create profile' }));
  expect(await screen.findByText('Library of Alex 1')).toBeVisible();
  expect(api.profileSelect).toHaveBeenCalledWith(1);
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
