import { fireEvent, render, screen } from '@testing-library/react';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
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

    expect(
      screen.getByText('2 fields need attention.').closest('[role="alert"]'),
    ).toBeInTheDocument();
    const address = screen.getByLabelText('Share address');
    expect(address).toHaveAttribute('aria-invalid', 'true');
    expect(address).toHaveAccessibleDescription(
      'Enter an address such as smb://nas/films.',
    );
    expect(address).toHaveFocus();
    expect(invoke).toHaveBeenCalledWith('announce', {
      text: 'Enter an address such as smb://nas/films.',
    });
  });
});

it('lets the keyboard consume Back before the source dialog restores its opener', () => {
  render(<A11ySpike />);
  const opener = screen.getByRole('button', { name: 'Add a network source' });
  opener.focus();
  fireEvent.click(opener);
  const field = screen.getByLabelText('Share address');
  fireEvent.keyDown(field, { key: 'Enter' });
  const a = screen.getByRole('button', { name: 'a' });
  fireEvent.click(a);
  fireEvent.keyDown(a, { key: 'Escape' });
  expect(field).toHaveValue('');
  fireEvent.keyDown(a, { key: 'Backspace' });
  expect(field).toHaveFocus();
  expect(screen.getByRole('dialog')).toBeVisible();
  fireEvent.keyDown(field, { key: 'Backspace' });
  expect(opener).toHaveFocus();
});
