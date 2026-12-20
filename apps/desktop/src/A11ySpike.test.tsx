import { fireEvent, render, screen } from '@testing-library/react';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { A11ySpike, validate } from './A11ySpike';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve()),
}));

beforeAll(() => {
  // jsdom does not implement modal dialogs.
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
    this.open = false;
  };
});

describe('validate', () => {
  it('accepts an SMB address and a 4-digit PIN', () => {
    expect(
      validate({
        address: 'smb://nas/films',
        username: '',
        password: '',
        pin: '1234',
      }),
    ).toEqual({});
  });

  it('rejects a bad address and PIN', () => {
    const errors = validate({
      address: 'nas',
      username: '',
      password: '',
      pin: '12',
    });
    expect(Object.keys(errors)).toEqual(['address', 'pin']);
  });
});

describe('A11ySpike', () => {
  it('announces errors and links each one to its field', () => {
    render(<A11ySpike />);
    fireEvent.click(
      screen.getByRole('button', { name: 'Add a network source' }),
    );
    fireEvent.click(screen.getByRole('button', { name: 'Add source' }));

    expect(screen.getByRole('alert')).toHaveTextContent(
      '2 fields need attention.',
    );
    const address = screen.getByLabelText('Share address');
    expect(address).toHaveAttribute('aria-invalid', 'true');
    expect(address).toHaveAccessibleDescription(
      'Enter an address such as smb://nas/films.',
    );
    expect(address).toHaveFocus();
  });
});
