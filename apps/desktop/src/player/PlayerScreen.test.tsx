import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import type { PlayerState } from '../api/player';
import { pressRemoteKey } from '../nav/remoteKeys';
import { BAR_HIDE_MS, PlayerScreen } from './PlayerScreen';

const api = vi.hoisted(() => ({
  emit: (_state: PlayerState) => {},
  chooseNext: vi.fn(() => Promise.resolve()),
  playerLoad: vi.fn(() => Promise.resolve()),
  playerSeek: vi.fn(() => Promise.resolve()),
  playerSetAudioTrack: vi.fn((_id: string) => Promise.resolve()),
  playerSetSubtitleTrack: vi.fn((_id: string | null) => Promise.resolve()),
  playerStop: vi.fn(() => Promise.resolve()),
  playerTogglePause: vi.fn(() => Promise.resolve()),
}));

vi.mock('../api/player', () => ({
  playerLoad: api.playerLoad,
  chooseNext: api.chooseNext,
  playerSeek: api.playerSeek,
  playerSetAudioTrack: api.playerSetAudioTrack,
  playerSetSubtitleTrack: api.playerSetSubtitleTrack,
  playerSubtitleSettings: vi.fn(async () => ({
    size: 'medium',
    color: 'white',
    background: 'none',
    delay_ms: 0,
  })),
  playerStop: api.playerStop,
  playerTogglePause: api.playerTogglePause,
  onPlayerState: vi.fn((handler: (state: PlayerState) => void) => {
    api.emit = handler;
    return Promise.resolve(() => {});
  }),
}));

const fullscreen = vi.hoisted(() => ({ value: false, set: vi.fn() }));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    isFullscreen: () => Promise.resolve(fullscreen.value),
    setFullscreen: (value: boolean) => {
      fullscreen.set(value);
      fullscreen.value = value;
      return Promise.resolve();
    },
  }),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.resolve()),
}));

async function renderPlayer(onBack = vi.fn()) {
  const view = render(
    <PlayerScreen path="/videos/film.mkv" title="film" onBack={onBack} />,
  );
  await act(async () => {});
  return { ...view, onBack };
}

describe('PlayerScreen', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    fullscreen.value = false;
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('neither loads nor enters full screen when closed right away', async () => {
    const view = render(
      <PlayerScreen path="/videos/film.mkv" title="film" onBack={vi.fn()} />,
    );
    view.unmount();
    await act(async () => {});
    expect(api.playerLoad).not.toHaveBeenCalled();
    expect(api.playerStop).toHaveBeenCalled();
    expect(fullscreen.set).not.toHaveBeenCalled();
  });

  it('loads the file and enters full screen', async () => {
    await renderPlayer();
    expect(api.playerLoad).toHaveBeenCalledWith('/videos/film.mkv');
    expect(fullscreen.set).toHaveBeenCalledWith(true);
  });

  it('shows the title, position and duration', async () => {
    await renderPlayer();
    act(() => {
      api.emit({ name: 'duration', value: 5400 });
      api.emit({ name: 'time-pos', value: 75 });
    });
    expect(screen.getByText('film')).toBeInTheDocument();
    expect(screen.getByText('1:15 / 1:30:00')).toBeInTheDocument();
  });

  it('maps keys to pause and seeks', async () => {
    await renderPlayer();
    fireEvent.keyDown(window, { key: ' ' });
    fireEvent.keyDown(window, { key: 'ArrowRight' });
    fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(api.playerTogglePause).toHaveBeenCalledTimes(1);
    expect(api.playerSeek).toHaveBeenNthCalledWith(1, 10);
    expect(api.playerSeek).toHaveBeenNthCalledWith(2, -60);
  });

  it('ignores key repeats except for seeks', async () => {
    const onBack = vi.fn();
    await renderPlayer(onBack);
    fireEvent.keyDown(window, { key: 'Enter', repeat: true });
    fireEvent.keyDown(window, { key: 'Escape', repeat: true });
    expect(api.playerTogglePause).not.toHaveBeenCalled();
    expect(onBack).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: 'ArrowRight', repeat: true });
    expect(api.playerSeek).toHaveBeenCalledWith(10);
  });

  it('moves focus to the player and ignores shortcuts with modifiers', async () => {
    await renderPlayer();
    expect(screen.getByRole('region')).toHaveFocus();
    fireEvent.keyDown(window, { key: 'ArrowLeft', altKey: true });
    fireEvent.keyDown(window, { key: ' ', ctrlKey: true });
    fireEvent.keyDown(window, { key: 'ArrowUp', metaKey: true });
    expect(api.playerSeek).not.toHaveBeenCalled();
    expect(api.playerTogglePause).not.toHaveBeenCalled();
  });

  it('hides the bar while playing and shows it again on a key', async () => {
    vi.useFakeTimers();
    await renderPlayer();
    const bar = screen.getByTestId('player-bar');
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS));
    expect(bar).toHaveClass('player__bar--hidden');
    fireEvent.keyDown(window, { key: 'ArrowLeft' });
    expect(bar).not.toHaveClass('player__bar--hidden');
  });

  it('keeps the bar while paused', async () => {
    vi.useFakeTimers();
    await renderPlayer();
    act(() => api.emit({ name: 'pause', value: true }));
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS * 2));
    expect(screen.getByTestId('player-bar')).not.toHaveClass(
      'player__bar--hidden',
    );
  });

  it('shows the bar again when mpv pauses by itself', async () => {
    vi.useFakeTimers();
    await renderPlayer();
    const bar = screen.getByTestId('player-bar');
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS));
    expect(bar).toHaveClass('player__bar--hidden');
    act(() => api.emit({ name: 'pause', value: true }));
    expect(bar).not.toHaveClass('player__bar--hidden');
  });

  it('ignores an error from the previous video', async () => {
    await renderPlayer();
    act(() =>
      api.emit({ name: 'error', value: 'late failure of the last video' }),
    );
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: ' ' });
    expect(api.playerTogglePause).toHaveBeenCalled();
  });

  it('does not announce a seek after the player closes', async () => {
    vi.useFakeTimers();
    const { unmount } = await renderPlayer();
    // jsdom defers a selection update after the focus; let it run.
    vi.advanceTimersByTime(0);
    fireEvent.keyDown(window, { key: 'ArrowRight' });
    await act(async () => {});
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it('announces only the last of several quick seeks', async () => {
    vi.useFakeTimers();
    await renderPlayer();
    fireEvent.keyDown(window, { key: 'ArrowRight' });
    fireEvent.keyDown(window, { key: 'ArrowRight', repeat: true });
    await act(async () => {});
    vi.mocked(invoke).mockClear();
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    const spoken = vi
      .mocked(invoke)
      .mock.calls.filter(([name]) => name === 'announce');
    expect(spoken).toHaveLength(1);
  });

  it('shows an error for an unreadable file and still goes back', async () => {
    const { onBack } = await renderPlayer();
    act(() => api.emit({ name: 'started' }));
    act(() => api.emit({ name: 'error', value: 'loading failed' }));
    expect(screen.getByRole('alert')).toHaveTextContent(
      'This video cannot be played.',
    );
    fireEvent.keyDown(window, { key: ' ' });
    expect(api.playerTogglePause).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onBack).toHaveBeenCalled();
  });

  it('lets a remote choose or cancel the pending episode', async () => {
    await renderPlayer();
    act(() =>
      api.emit({
        name: 'up-next',
        value: { path: '/videos/Episode 2.mp4', seconds: 10, session: 8 },
      }),
    );
    expect(screen.getByRole('button', { name: 'Play now' })).toHaveFocus();
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(api.chooseNext).toHaveBeenCalledWith(8, true);
    fireEvent.keyDown(window, { key: 'ArrowRight' });
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
    fireEvent.keyDown(window, { key: 'Enter' });
    expect(api.chooseNext).toHaveBeenCalledWith(8, false);
    act(() =>
      api.emit({ name: 'playing-item', value: '/videos/Episode 2.mp4' }),
    );
    expect(
      screen.queryByRole('button', { name: 'Cancel' }),
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole('region', { name: 'Player: Episode 2' }),
    ).toHaveFocus();
    expect(api.playerLoad).toHaveBeenCalledTimes(1);
  });

  it('takes a first remote Back as cancelling the prompt, the next as leaving', async () => {
    const { onBack } = await renderPlayer();
    act(() =>
      api.emit({
        name: 'up-next',
        value: { path: '/videos/Episode 2.mp4', seconds: 10, session: 8 },
      }),
    );
    act(() => pressRemoteKey('back'));
    expect(api.chooseNext).toHaveBeenCalledWith(8, false);
    expect(onBack).not.toHaveBeenCalled();
    act(() => api.emit({ name: 'up-next', value: null }));
    act(() => pressRemoteKey('back'));
    expect(onBack).toHaveBeenCalled();
  });

  it('stops playback and leaves full screen when closed', async () => {
    const { unmount } = await renderPlayer();
    unmount();
    expect(api.playerStop).toHaveBeenCalled();
    expect(fullscreen.set).toHaveBeenLastCalledWith(false);
  });

  describe('audio and subtitles', () => {
    const ready = {
      name: 'tracks' as const,
      value: {
        status: 'ready' as const,
        audio_tracks: [
          { id: 'aud_1', label: 'English' },
          { id: 'aud_2', label: 'French' },
        ],
        subtitle_tracks: [{ id: 'sub_1', label: 'French' }],
        audio_track_id: 'aud_1',
        subtitle_track_id: null,
      },
    };

    it('opens the menu with T, chooses with the keys and announces it', async () => {
      await renderPlayer();
      act(() => api.emit(ready));
      fireEvent.keyDown(window, { key: 't' });
      expect(screen.getByRole('menu')).toBeInTheDocument();
      fireEvent.keyDown(window, { key: 'ArrowDown' });
      expect(screen.getAllByRole('menuitemradio')[1]).toHaveFocus();
      fireEvent.keyDown(window, { key: 'Enter' });
      expect(api.playerSetAudioTrack).toHaveBeenCalledWith('aud_2');
      await act(async () => {});
      expect(screen.getByRole('status')).toHaveTextContent('Audio: French');
      // The menu handles the keys: the video neither pauses nor seeks.
      expect(api.playerTogglePause).not.toHaveBeenCalled();
      expect(api.playerSeek).not.toHaveBeenCalled();
    });

    it('announces when the track cannot be changed', async () => {
      vi.spyOn(console, 'error').mockImplementation(() => {});
      api.playerSetAudioTrack.mockRejectedValueOnce(new Error('refused'));
      await renderPlayer();
      act(() => api.emit(ready));
      fireEvent.keyDown(window, { key: 't' });
      fireEvent.keyDown(window, { key: 'ArrowDown' });
      fireEvent.keyDown(window, { key: 'Enter' });
      await act(async () => {});
      expect(screen.getByRole('status')).toHaveTextContent(
        'Could not change the audio track',
      );
    });

    it('closes the menu with Escape without leaving the video', async () => {
      const { onBack } = await renderPlayer();
      act(() => api.emit(ready));
      fireEvent.keyDown(window, { key: 't' });
      fireEvent.keyDown(window, { key: 'Escape' });
      expect(screen.queryByRole('menu')).not.toBeInTheDocument();
      expect(onBack).not.toHaveBeenCalled();
      expect(document.activeElement).not.toBe(document.body);
    });

    it('does not seek with Left and Right while the menu is open', async () => {
      await renderPlayer();
      act(() => api.emit(ready));
      fireEvent.keyDown(window, { key: 't' });
      const first = screen.getAllByRole('menuitemradio')[0];
      expect(first).toHaveFocus();
      fireEvent.keyDown(window, { key: 'ArrowLeft' });
      fireEvent.keyDown(window, { key: 'ArrowRight' });
      expect(api.playerSeek).not.toHaveBeenCalled();
      expect(screen.getByRole('menu')).toBeInTheDocument();
      expect(first).toHaveFocus();
    });

    it('says tracks are not available before the file is loaded', async () => {
      await renderPlayer();
      fireEvent.keyDown(window, { key: 't' });
      expect(screen.queryByRole('menu')).not.toBeInTheDocument();
      expect(screen.getByRole('status')).toHaveTextContent('not available yet');
    });
  });
});
