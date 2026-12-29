import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { extensionSourceList, extensionSources } from '../api/extensions';
import { Sources } from './Sources';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/extensions', () => ({
  extensionSources: vi.fn(async () => [{ id: 'a.b', name: 'Archive' }]),
  extensionSourceList: vi.fn(),
  extensionArtwork: vi.fn(),
  onExtensionsChanged: vi.fn(),
  onWidgetsChanged: vi.fn(),
  extensionWidgets: vi.fn(),
  extensionWidgetAction: vi.fn(),
}));

const film = {
  id: 'Film',
  title: 'Film',
  year: 2012,
  description: 'Licence: CC BY 3.0.',
  artwork_url: null,
};

it('explains a failure, retries and plays an item', async () => {
  vi.mocked(extensionSourceList)
    .mockRejectedValueOnce('The service of Archive is unavailable.')
    .mockResolvedValue({ items: [film], next: null });
  const play = vi.fn();
  render(<Sources onPlay={play} />);
  expect(await screen.findByRole('alert')).toHaveTextContent('unavailable');
  fireEvent.click(screen.getByRole('button', { name: 'Retry Archive' }));
  expect(await screen.findByText('Licence: CC BY 3.0.')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Play Film' }));
  expect(play).toHaveBeenCalledWith('a.b', film);
  expect(extensionSources).toHaveBeenCalled();
});
