import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { Tracks } from '../api/player';
import { applyAction, describeChange } from './subtitles';
import { TrackMenu, menuItems } from './TrackMenu';

const tracks: Tracks = {
  status: 'ready',
  audio_tracks: [
    { id: 'aud_1', label: 'English' },
    { id: 'aud_2', label: 'French' },
  ],
  subtitle_tracks: [{ id: 'sub_1', label: 'English' }],
  audio_track_id: 'aud_2',
  subtitle_track_id: 'sub_1',
};

function renderMenu(value: Tracks = tracks) {
  const onChoose = vi.fn();
  const onClose = vi.fn();
  render(<TrackMenu tracks={value} onChoose={onChoose} onClose={onClose} />);
  return { onChoose, onClose };
}

describe('TrackMenu', () => {
  it('lists audio tracks, then Off and the subtitles', () => {
    expect(
      menuItems(tracks).map(i => `${i.kind}:${i.label}:${i.checked}`),
    ).toEqual([
      'audio:English:false',
      'audio:French:true',
      'subtitle:Off:false',
      'subtitle:English:true',
    ]);
  });

  it('focuses the current audio track and shows the selection', () => {
    renderMenu();
    const current = screen.getByRole('menuitemradio', { name: /French/ });
    expect(current).toHaveFocus();
    expect(current).toHaveAttribute('aria-checked', 'true');
  });

  it('moves with the arrows, wrapping around, and chooses with Enter', () => {
    const { onChoose } = renderMenu();
    fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(screen.getByRole('menuitemradio', { name: /Off/ })).toHaveFocus();
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(onChoose).toHaveBeenCalledWith('subtitle', null, 'Off');
    fireEvent.keyDown(window, { key: 'ArrowUp' });
    fireEvent.keyDown(window, { key: 'ArrowUp' });
    fireEvent.keyDown(window, { key: 'ArrowUp' });
    expect(screen.getAllByRole('menuitemradio')[3]).toHaveFocus();
  });

  it('closes with Escape', () => {
    const { onClose } = renderMenu();
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('ignores shortcuts with a modifier and repeated Enter', () => {
    const { onChoose, onClose } = renderMenu();
    fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });
    fireEvent.keyDown(window, { key: 't', metaKey: true });
    fireEvent.keyDown(window, { key: 'Enter', repeat: true });
    expect(onChoose).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it('chooses a track with the mouse too', () => {
    const { onChoose } = renderMenu();
    fireEvent.click(
      screen.getByRole('menuitemradio', { name: /English/, checked: false }),
    );
    expect(onChoose).toHaveBeenCalledWith('audio', 'aud_1', 'English');
  });

  it('offers only Off when the file has no subtitles', () => {
    renderMenu({ ...tracks, subtitle_tracks: [], subtitle_track_id: null });
    expect(
      screen.getByRole('menuitemradio', { name: /Off/, checked: true }),
    ).toBeInTheDocument();
  });
});

describe('subtitle appearance', () => {
  const settings = {
    size: 'medium',
    color: 'white',
    background: 'none',
    delay_ms: 0,
  } as const;

  it('cycles the choices and moves the timing by steps', () => {
    expect(applyAction(settings, 'size')).toEqual({
      style: { size: 'large', color: 'white', background: 'none' },
    });
    expect(
      applyAction({ ...settings, background: 'black' }, 'background'),
    ).toEqual({
      style: { size: 'medium', color: 'white', background: 'none' },
    });
    expect(applyAction(settings, 'earlier')).toEqual({ delayMs: -100 });
    expect(describeChange('later', { ...settings, delay_ms: 200 })).toBe(
      'Subtitles 0.2 s later',
    );
    expect(describeChange('color', { ...settings, color: 'yellow' })).toBe(
      'Subtitle colour: yellow',
    );
  });

  it('is reached with the arrows and activated with Enter', () => {
    const onStyle = vi.fn();
    render(
      <TrackMenu
        tracks={tracks}
        subtitles={settings}
        onChoose={vi.fn()}
        onStyle={onStyle}
        onClose={vi.fn()}
      />,
    );
    // From French: Off, English, then the size.
    for (let step = 0; step < 3; step++)
      fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(
      screen.getByRole('menuitem', { name: 'Size: Medium' }),
    ).toHaveFocus();
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(onStyle).toHaveBeenCalledWith('size');
  });
});
