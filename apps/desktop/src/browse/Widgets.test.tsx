import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import {
  extensionWidgetAction,
  extensionWidgets,
  type Widget,
} from '../api/extensions';
import { Widgets } from './Widgets';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => {}) }));
vi.mock('../api/extensions', () => ({
  extensionWidgets: vi.fn(),
  extensionWidgetAction: vi.fn(),
  extensionArtwork: vi.fn(),
  onExtensionsChanged: vi.fn(async () => () => {}),
  onWidgetsChanged: vi.fn(async () => () => {}),
}));

const tile = (text: string): Widget => ({
  id: 'a.b',
  name: 'Timer',
  tile: {
    title: 'Sleep timer',
    body: { kind: 'text', text },
    actions: [{ id: 'start', label: 'Stop in 15 minutes' }],
  },
  error: null,
});

it('draws a tile and speaks its new state after an action', async () => {
  vi.mocked(extensionWidgets).mockResolvedValue([tile('Off')]);
  vi.mocked(extensionWidgetAction).mockResolvedValue(tile('Running'));
  render(<Widgets />);
  fireEvent.click(
    await screen.findByRole('button', { name: 'Stop in 15 minutes' }),
  );
  expect(extensionWidgetAction).toHaveBeenCalledWith('a.b', 'start');
  expect(await screen.findByText('Sleep timer. Running')).toBeInTheDocument();
});

it('explains a tile that cannot be drawn', async () => {
  vi.mocked(extensionWidgets).mockResolvedValue([
    { id: 'a.b', name: 'Timer', tile: null, error: 'Timer failed.' },
  ]);
  render(<Widgets />);
  expect(await screen.findByRole('alert')).toHaveTextContent('Timer failed.');
});

it('keeps the focus on the tile when an action replaces its buttons', async () => {
  const running = tile('Running');
  running.tile!.actions = [{ id: 'cancel', label: 'Cancel' }];
  vi.mocked(extensionWidgets).mockResolvedValue([tile('Off')]);
  vi.mocked(extensionWidgetAction).mockResolvedValue(running);
  render(<Widgets />);
  const start = await screen.findByRole('button', {
    name: 'Stop in 15 minutes',
  });
  start.focus();
  fireEvent.click(start);
  expect(await screen.findByRole('button', { name: 'Cancel' })).toHaveFocus();
});
