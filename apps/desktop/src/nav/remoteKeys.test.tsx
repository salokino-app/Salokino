import { act, render, screen } from '@testing-library/react';
import { useRef, useState } from 'react';
import { beforeEach, expect, it, vi } from 'vitest';
import { forgetFocus } from './focus';
import { NavScreen } from './NavScreen';
import { pressRemoteKey, type RemoteKey } from './remoteKeys';
import { useModalDialog } from './useModalDialog';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));

function Example({ onBack }: { onBack: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { show } = useModalDialog(dialog);
  const [count, setCount] = useState(0);
  const [sort, setSort] = useState('a');
  return (
    <NavScreen name="remote" onBack={onBack}>
      <button onClick={() => setCount(count + 1)}>Count {count}</button>
      <button onClick={show}>Open</button>
      <select
        aria-label="Sort"
        value={sort}
        onChange={event => setSort(event.target.value)}
      >
        <option value="a">A</option>
        <option value="b">B</option>
      </select>
      <dialog ref={dialog} aria-label="Question">
        <button>Yes</button>
      </dialog>
    </NavScreen>
  );
}

const press = (key: RemoteKey) => act(() => pressRemoteKey(key));

beforeEach(() => {
  forgetFocus();
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute('open');
  };
});

it('clicks, opens and closes dialogs, and goes back like the TV keys', () => {
  const back = vi.fn();
  render(<Example onBack={back} />);
  press('enter');
  expect(screen.getByRole('button', { name: 'Count 1' })).toBeTruthy();

  screen.getByRole('button', { name: 'Open' }).focus();
  press('enter');
  expect(screen.getByRole('dialog', { name: 'Question' })).toBeTruthy();
  // Back closes the dialog only, and the focus returns to its opener.
  press('back');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(back).not.toHaveBeenCalled();
  expect(document.activeElement?.textContent).toBe('Open');
  press('back');
  expect(back).toHaveBeenCalledTimes(1);

  const sort = screen.getByLabelText<HTMLSelectElement>('Sort');
  sort.focus();
  press('enter');
  expect(sort.value).toBe('b');
});
