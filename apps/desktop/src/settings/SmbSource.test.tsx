import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SmbSource } from './SmbSource';
import * as library from '../api/library';

vi.mock('../api/library', () => ({
  libraryAddSmbSource: vi.fn(() => Promise.resolve({ name: 'NAS' })),
  libraryDiscoverSmb: vi.fn(() =>
    Promise.resolve([{ name: 'Attic', address: '192.168.1.5' }]),
  ),
}));

const type = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe('SmbSource', () => {
  it('adds a share with its login and announces it', async () => {
    const onAdded = vi.fn();
    render(<SmbSource onAdded={onAdded} />);
    expect(screen.getByRole('button', { name: 'Add share' })).toBeDisabled();
    type('Share source name', 'NAS');
    type('Server', 'nas.local');
    type('Share', 'media');
    type('User name (empty for guest)', 'demo');
    type('Password', 'secret');
    fireEvent.click(screen.getByRole('button', { name: 'Add share' }));
    expect(library.libraryAddSmbSource).toHaveBeenCalledWith({
      name: 'NAS',
      server: 'nas.local',
      share: 'media',
      username: 'demo',
      password: 'secret',
    });
    await screen.findByText('NAS added, scanning.');
    expect(onAdded).toHaveBeenCalled();
    expect(screen.getByLabelText('Password')).toHaveValue('');
  });

  it('fills the server from the search, without replacing manual entry', async () => {
    render(<SmbSource onAdded={() => {}} />);
    fireEvent.click(screen.getByRole('button', { name: 'Search for servers' }));
    fireEvent.click(
      await screen.findByRole('button', { name: 'Use Attic (192.168.1.5)' }),
    );
    expect(screen.getByLabelText('Server')).toHaveValue('192.168.1.5');
    type('Server', 'other');
    expect(screen.getByLabelText('Server')).toHaveValue('other');
  });
});
