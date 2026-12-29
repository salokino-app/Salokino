import { fireEvent, render, screen } from '@testing-library/react';
import { useRef, useState } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { forgetFocus } from './focus';
import { NavScreen } from './NavScreen';
import { useModalDialog } from './useModalDialog';

// jsdom has no layout: every element reports a box from data-col / data-row.
beforeAll(() => {
  HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
    const col = Number(this.dataset.col ?? 0);
    const row = Number(this.dataset.row ?? 0);
    return new DOMRect(col * 100, row * 100, 80, 80);
  };
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
    this.open = true;
  };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
    this.open = false;
    this.dispatchEvent(new Event('close'));
  };
});

afterEach(forgetFocus);

const ROWS = [
  { title: 'Continue watching', items: ['Sintel', 'Tears of Steel', 'Spring'] },
  { title: 'Recently added', items: ['Cosmos', 'Elephants'] },
];

/** A stand-in for the home screen: horizontal rows of tiles. */
function Rows() {
  return (
    <>
      {ROWS.map((row, r) => (
        <section key={row.title} aria-label={row.title}>
          {row.items.map((label, c) => (
            <button
              key={label}
              type="button"
              data-nav-id={label}
              data-row={r}
              data-col={c}
            >
              {label}
            </button>
          ))}
        </section>
      ))}
    </>
  );
}

const key = (name: string) => fireEvent.keyDown(window, { key: name });
const tile = (name: string) => screen.getByRole('button', { name });

describe('NavScreen rows', () => {
  it('focuses the first tile on open', () => {
    render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    expect(tile('Sintel')).toHaveFocus();
  });

  it('moves through the rows with the arrows', () => {
    render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    key('ArrowRight');
    expect(tile('Tears of Steel')).toHaveFocus();
    key('ArrowDown');
    expect(tile('Elephants')).toHaveFocus();
    key('ArrowLeft');
    expect(tile('Cosmos')).toHaveFocus();
    key('ArrowUp');
    expect(tile('Sintel')).toHaveFocus();
    key('ArrowLeft');
    expect(tile('Sintel')).toHaveFocus();
  });

  it('keeps the column across a shorter row, like a TV', () => {
    render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    key('ArrowRight');
    key('ArrowRight');
    expect(tile('Spring')).toHaveFocus();
    key('ArrowDown');
    expect(tile('Elephants')).toHaveFocus();
    key('ArrowUp');
    expect(tile('Spring')).toHaveFocus();
  });

  it('forgets the column after a sideways move or a click', () => {
    render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    key('ArrowRight');
    key('ArrowRight');
    key('ArrowDown');
    key('ArrowLeft');
    expect(tile('Cosmos')).toHaveFocus();
    key('ArrowUp');
    expect(tile('Sintel')).toHaveFocus();
    tile('Elephants').focus();
    key('ArrowUp');
    expect(tile('Tears of Steel')).toHaveFocus();
  });

  it('activates the focused element with Enter', () => {
    const onOpen = vi.fn();
    render(
      <NavScreen name="home">
        <div role="button" tabIndex={0} onClick={onOpen} data-nav-id="card">
          Card
        </div>
      </NavScreen>,
    );
    fireEvent.keyDown(screen.getByRole('button'), { key: 'Enter' });
    expect(onOpen).toHaveBeenCalled();
  });

  it('calls onBack with Escape, Backspace and BrowserBack', () => {
    const onBack = vi.fn();
    render(
      <NavScreen name="home" onBack={onBack}>
        <Rows />
      </NavScreen>,
    );
    for (const name of ['Escape', 'Backspace', 'BrowserBack']) key(name);
    expect(onBack).toHaveBeenCalledTimes(3);
  });

  it('leaves Up and Down to a select', () => {
    render(
      <NavScreen name="settings">
        <select aria-label="Language" data-row={0} data-col={0}>
          <option>English</option>
          <option>French</option>
        </select>
        <button type="button" data-row={1} data-col={0}>
          Save
        </button>
      </NavScreen>,
    );
    const select = screen.getByRole('combobox', { name: 'Language' });
    select.focus();
    fireEvent.keyDown(select, { key: 'ArrowDown' });
    expect(select).toHaveFocus();
    fireEvent.keyDown(select, { key: 'ArrowUp' });
    expect(select).toHaveFocus();
  });

  it('ignores a held Back key', () => {
    const onBack = vi.fn();
    render(
      <NavScreen name="home" onBack={onBack}>
        <Rows />
      </NavScreen>,
    );
    fireEvent.keyDown(window, { key: 'Escape' });
    fireEvent.keyDown(window, { key: 'Escape', repeat: true });
    expect(onBack).toHaveBeenCalledTimes(1);
  });

  it("cancels the browser's own click on a held Enter", () => {
    render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    expect(
      fireEvent.keyDown(tile('Sintel'), { key: 'Enter', repeat: true }),
    ).toBe(false);
    expect(fireEvent.keyDown(tile('Sintel'), { key: 'a', repeat: true })).toBe(
      true,
    );
  });

  it('moves the focus again when the focused tile disappears', async () => {
    const { rerender } = render(
      <NavScreen name="home">
        <Rows />
      </NavScreen>,
    );
    expect(tile('Sintel')).toHaveFocus();
    rerender(
      <NavScreen name="home">
        <button type="button" data-nav-id="other">
          Other
        </button>
      </NavScreen>,
    );
    await Promise.resolve();
    expect(tile('Other')).toHaveFocus();
  });
});

function Flow() {
  const [open, setOpen] = useState(false);
  return open ? (
    <NavScreen name="player" onBack={() => setOpen(false)}>
      <p>Playing</p>
    </NavScreen>
  ) : (
    <NavScreen name="home">
      <Rows />
      <button
        type="button"
        data-nav-id="play"
        data-row="2"
        onClick={() => setOpen(true)}
      >
        Play
      </button>
    </NavScreen>
  );
}

describe('focus restore on Back', () => {
  it('returns to the tile that was selected', async () => {
    render(<Flow />);
    key('ArrowDown');
    key('ArrowRight');
    expect(tile('Elephants')).toHaveFocus();
    key('ArrowDown');
    expect(tile('Play')).toHaveFocus();
    fireEvent.click(tile('Play'));
    expect(screen.getByText('Playing')).toBeInTheDocument();
    key('Escape');
    await screen.findByRole('button', { name: 'Play' });
    expect(tile('Play')).toHaveFocus();
  });

  it('waits for a tile that loads later', async () => {
    function Late({ loaded }: { loaded: boolean }) {
      return (
        <NavScreen name="late">
          <button type="button" data-nav-id="refresh">
            Refresh
          </button>
          {loaded && (
            <button type="button" data-nav-id="b" data-row="1">
              B
            </button>
          )}
        </NavScreen>
      );
    }
    const first = render(<Late loaded />);
    key('ArrowDown');
    expect(tile('B')).toHaveFocus();
    first.unmount();
    const second = render(<Late loaded={false} />);
    expect(tile('Refresh')).toHaveFocus();
    second.rerender(<Late loaded />);
    await Promise.resolve();
    expect(tile('B')).toHaveFocus();
  });
});

function WithDialog({ onBack }: { onBack: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const modal = useModalDialog(ref);
  return (
    <NavScreen name="settings" onBack={onBack}>
      <button type="button" data-nav-id="open" onClick={modal.show}>
        Open
      </button>
      <button type="button" data-nav-id="other" data-row="1">
        Other
      </button>
      <dialog ref={ref} aria-label="Confirm">
        <button type="button" data-nav-id="no" onClick={modal.close}>
          No
        </button>
        <button type="button" data-nav-id="yes" data-col="1">
          Yes
        </button>
      </dialog>
    </NavScreen>
  );
}

describe('dialog focus', () => {
  it('traps the focus, closes with Back and restores the opener', () => {
    const onBack = vi.fn();
    render(<WithDialog onBack={onBack} />);
    expect(tile('Open')).toHaveFocus();
    fireEvent.click(tile('Open'));
    expect(tile('No')).toHaveFocus();

    // The arrows stay in the dialog, even towards the screen behind it.
    key('ArrowDown');
    expect(tile('No')).toHaveFocus();
    key('ArrowRight');
    expect(tile('Yes')).toHaveFocus();
    fireEvent.keyDown(tile('Yes'), { key: 'Tab' });
    expect(tile('No')).toHaveFocus();

    fireEvent.keyDown(tile('No'), { key: 'Escape' });
    expect(document.querySelector('dialog')).not.toHaveAttribute('open');
    expect(tile('Open')).toHaveFocus();
    expect(onBack).not.toHaveBeenCalled();
  });

  it('restores the opener after a button closes the dialog', () => {
    render(<WithDialog onBack={vi.fn()} />);
    fireEvent.click(tile('Open'));
    fireEvent.click(tile('No'));
    expect(tile('Open')).toHaveFocus();
  });
});

describe('default focus', () => {
  it('focuses the item named by data-nav-default instead of the first', () => {
    render(
      <NavScreen name="home">
        <button type="button" data-nav-id="menu">
          Menu
        </button>
        <button type="button" data-nav-id="video" data-nav-default data-row="1">
          Video
        </button>
      </NavScreen>,
    );
    expect(tile('Video')).toHaveFocus();
  });

  it('moves to a default that loads after the first item got the focus', async () => {
    const Home = ({ loaded }: { loaded: boolean }) => (
      <NavScreen name="home">
        <button type="button" data-nav-id="menu">
          Menu
        </button>
        {loaded && (
          <button
            type="button"
            data-nav-id="video"
            data-nav-default
            data-row="1"
          >
            Video
          </button>
        )}
      </NavScreen>
    );
    const view = render(<Home loaded={false} />);
    expect(tile('Menu')).toHaveFocus();
    view.rerender(<Home loaded />);
    await Promise.resolve();
    expect(tile('Video')).toHaveFocus();
  });

  it('does not steal the focus once the user moved', async () => {
    const Home = ({ loaded }: { loaded: boolean }) => (
      <NavScreen name="home">
        <button type="button" data-nav-id="menu">
          Menu
        </button>
        <button type="button" data-nav-id="other" data-row="1">
          Other
        </button>
        {loaded && (
          <button
            type="button"
            data-nav-id="video"
            data-nav-default
            data-row="2"
          >
            Video
          </button>
        )}
      </NavScreen>
    );
    const view = render(<Home loaded={false} />);
    key('ArrowDown');
    view.rerender(<Home loaded />);
    await Promise.resolve();
    expect(tile('Other')).toHaveFocus();
  });
});

describe('lost focus', () => {
  it('goes to the nearest surviving item, not the first', async () => {
    const List = ({ items }: { items: string[] }) => (
      <NavScreen name="list">
        {items.map((label, i) => (
          <button key={label} type="button" data-nav-id={label} data-row={i}>
            {label}
          </button>
        ))}
      </NavScreen>
    );
    const view = render(<List items={['A', 'B', 'C', 'D']} />);
    key('ArrowDown');
    key('ArrowDown');
    expect(tile('C')).toHaveFocus();
    view.rerender(<List items={['A', 'B', 'D']} />);
    await Promise.resolve();
    expect(tile('D')).toHaveFocus();
    key('ArrowDown');
    view.rerender(<List items={['A', 'B']} />);
    await Promise.resolve();
    expect(tile('B')).toHaveFocus();
  });
});

describe('IME and modifiers', () => {
  it('ignores Back while composing text', () => {
    const onBack = vi.fn();
    render(
      <NavScreen name="home" onBack={onBack}>
        <Rows />
      </NavScreen>,
    );
    fireEvent.keyDown(window, { key: 'Escape', isComposing: true });
    fireEvent.keyDown(window, { key: 'Escape', keyCode: 229 });
    expect(onBack).not.toHaveBeenCalled();
  });

  it('does not close a dialog on Escape while composing', () => {
    render(<WithDialog onBack={vi.fn()} />);
    fireEvent.click(tile('Open'));
    fireEvent.keyDown(tile('No'), { key: 'Escape', isComposing: true });
    fireEvent.keyDown(tile('No'), { key: 'Escape', keyCode: 229 });
    expect(document.querySelector('dialog')).toHaveAttribute('open');
  });

  it('does not close a dialog on Alt, Ctrl or Meta + Back', () => {
    render(<WithDialog onBack={vi.fn()} />);
    fireEvent.click(tile('Open'));
    fireEvent.keyDown(tile('No'), { key: 'Escape', altKey: true });
    fireEvent.keyDown(tile('No'), { key: 'Backspace', ctrlKey: true });
    fireEvent.keyDown(tile('No'), { key: 'Escape', metaKey: true });
    expect(document.querySelector('dialog')).toHaveAttribute('open');
  });

  it('ignores a held Back key in a dialog', () => {
    render(<WithDialog onBack={vi.fn()} />);
    fireEvent.click(tile('Open'));
    fireEvent.keyDown(tile('No'), { key: 'Escape', repeat: true });
    expect(document.querySelector('dialog')).toHaveAttribute('open');
  });
});
