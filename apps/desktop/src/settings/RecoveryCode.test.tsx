import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { RecoveryCode } from './RecoveryCode';

beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

it('focuses the explanation and closes only on the explicit button', () => {
  const onClose = vi.fn();
  render(<RecoveryCode code="AB-12" onClose={onClose} />);
  const dialog = screen.getByRole('dialog', { name: 'Recovery code' });
  expect(dialog).toHaveAccessibleDescription(/not shown again/);
  expect(document.activeElement).toHaveTextContent('A B - 1 2');
  expect(screen.getAllByRole('button')).toHaveLength(1);

  for (const key of ['Escape', 'Backspace', 'BrowserBack', 'GoBack'])
    fireEvent.keyDown(document.activeElement!, { key });
  // The browser's own request to close, such as Escape on a native dialog.
  expect(fireEvent(dialog, new Event('cancel', { cancelable: true }))).toBe(
    false,
  );
  expect(dialog).toHaveAttribute('open');
  expect(onClose).not.toHaveBeenCalled();
  expect(screen.getAllByText(/then choose “I wrote it down”/)).not.toEqual([]);

  fireEvent.click(screen.getByRole('button', { name: 'I wrote it down' }));
  expect(onClose).toHaveBeenCalledOnce();
  expect(dialog).not.toHaveAttribute('open');
});
