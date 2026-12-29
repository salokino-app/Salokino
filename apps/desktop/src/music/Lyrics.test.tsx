import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { musicLyrics } from '../api/music';
import { Lyrics } from './Lyrics';

vi.mock('../api/music', () => ({ musicLyrics: vi.fn() }));

it('marks the line at the position, also after a seek, without announcing', async () => {
  vi.mocked(musicLyrics).mockResolvedValue({
    kind: 'synced',
    lines: [
      { ms: 0, text: 'one' },
      { ms: 10000, text: 'two' },
      { ms: 20000, text: 'three' },
    ],
  });
  const view = render(<Lyrics trackId={1} position={11} />);
  const current = () => view.container.querySelector('[aria-current]');
  await screen.findByText('two');
  expect(current()?.textContent).toBe('two');
  view.rerender(<Lyrics trackId={1} position={25} />);
  expect(current()?.textContent).toBe('three');
  view.rerender(<Lyrics trackId={1} position={2} />);
  expect(current()?.textContent).toBe('one');
  expect(view.container.querySelector('[aria-live], [role=status]')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Lyrics: shown' }));
  expect(screen.queryByText('one')).toBeNull();
});

it('shows nothing without lyrics or after an error', async () => {
  vi.mocked(musicLyrics).mockRejectedValue('unreadable');
  const view = render(<Lyrics trackId={2} position={0} />);
  await Promise.resolve();
  expect(view.container.textContent).toBe('');
});
