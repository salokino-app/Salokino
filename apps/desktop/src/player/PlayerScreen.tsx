import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Announcer } from '../Announcer';
import {
  onPlayerState,
  playerLoad,
  playerSeek,
  playerStop,
  playerTogglePause,
  type PlayerState,
} from '../api/player';
import { formatTime } from './format';
import { LONG_SEEK, SHORT_SEEK, playerAction } from './keys';

/** How long the bar stays on screen after the last key or mouse move. */
export const BAR_HIDE_MS = 3000;

/**
 * Full-screen playback of one video. libmpv draws the video beneath the
 * transparent webview; this screen only draws the bar over it.
 */
export function PlayerScreen({
  path,
  title,
  onBack,
}: {
  path: string;
  title: string;
  onBack: () => void;
}) {
  const [paused, setPaused] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [error, setError] = useState('');
  const [bar, setBar] = useState({ visible: true, activity: 0 });
  const barVisible = bar.visible;
  // Spoken by screen readers. Only discrete events go here, never the clock,
  // which changes several times per second.
  const [announcement, setAnnouncementState] = useState({ message: '', id: 0 });
  const announce = useCallback(
    (message: string) =>
      setAnnouncementState(previous => ({ message, id: previous.id + 1 })),
    [],
  );
  const position$ = useRef(0);
  const duration$ = useRef(0);
  // Announcement timers started by `seek`, cleared when the screen closes.
  const section = useRef<HTMLElement>(null);
  const seekTimers = useRef(new Set<ReturnType<typeof setTimeout>>());

  // Shows the bar again; the effect below hides it after a delay.
  const wake = useCallback(() => {
    setBar(current => ({ visible: true, activity: current.activity + 1 }));
  }, []);

  useEffect(() => {
    // mpv reports an error after starting its file. An error received before
    // this screen's file started comes from the previous video.
    let started = false;
    const apply = (state: PlayerState) => {
      switch (state.name) {
        case 'pause':
          setPaused(state.value);
          // Also pauses on its own at the end of the file (keep-open).
          if (state.value) setBar(current => ({ ...current, visible: true }));
          announce(
            state.value
              ? `Paused at ${formatTime(position$.current)}`
              : 'Playing',
          );
          break;
        case 'time-pos':
          position$.current = state.value;
          setPosition(state.value);
          break;
        case 'duration':
          duration$.current = state.value;
          setDuration(state.value);
          break;
        case 'started':
          started = true;
          break;
        case 'error':
          if (started) setError(state.value);
          break;
      }
    };
    // Set when the screen closes before the file is loaded, so a late load
    // does not start the video behind the list.
    let cancelled = false;
    // Subscribe first, then load, so no state change is missed.
    const unlisten = onPlayerState(apply);
    unlisten
      .then(async () => {
        if (cancelled) return;
        await playerLoad(path);
        if (!cancelled) announce(`Playing ${title}`);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setError(String(reason));
      });
    return () => {
      cancelled = true;
      unlisten.then(stop => stop());
      void playerStop().catch(() => {});
    };
  }, [path, title, announce]);

  // The list button that opened the player is gone: without this, focus falls
  // back to the page and screen readers lose their place.
  useEffect(() => {
    section.current?.focus();
  }, []);

  // Enters full screen, and restores the previous mode when leaving.
  useEffect(() => {
    const window = getCurrentWindow();
    let cancelled = false;
    let wasFullscreen: boolean | undefined;
    window
      .isFullscreen()
      .then(value => {
        // The screen already closed: stay in the current mode.
        if (cancelled) return;
        wasFullscreen = value;
        return window.setFullscreen(true);
      })
      .catch(console.error);
    return () => {
      cancelled = true;
      if (wasFullscreen === false)
        void window.setFullscreen(false).catch(console.error);
    };
  }, []);

  useEffect(() => {
    const timers = seekTimers.current;
    return () => {
      timers.forEach(clearTimeout);
      timers.clear();
    };
  }, []);

  useEffect(() => {
    if (paused || error || !bar.visible) return;
    const timer = setTimeout(
      () => setBar(current => ({ ...current, visible: false })),
      BAR_HIDE_MS,
    );
    return () => clearTimeout(timer);
  }, [paused, error, bar]);

  const seek = useCallback(
    (seconds: number) => {
      void playerSeek(seconds)
        .then(() => {
          // Let mpv report the new position before announcing it. A held key
          // seeks repeatedly: only the last seek is announced.
          seekTimers.current.forEach(clearTimeout);
          seekTimers.current.clear();
          const timer = setTimeout(() => {
            seekTimers.current.delete(timer);
            announce(
              `${formatTime(position$.current)} of ${formatTime(duration$.current)}`,
            );
          }, 300);
          seekTimers.current.add(timer);
        })
        .catch(console.error);
    },
    [announce],
  );

  const togglePause = useCallback(
    () => void playerTogglePause().catch(console.error),
    [],
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // Shortcuts of the browser or the system (Alt+Left, Ctrl+Up) are not ours.
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      const target = event.target;
      // Keys typed in a form or a dialog belong to it, not to the player.
      if (target instanceof HTMLElement && target.closest('input, dialog'))
        return;
      const action = playerAction(event.key);
      if (!action) return;
      event.preventDefault();
      wake();
      // Holding a key repeats it: only seeking should follow.
      if (event.repeat && action.type !== 'seek') return;
      if (action.type === 'back') onBack();
      else if (error) return;
      else if (action.type === 'toggle-pause') togglePause();
      else seek(action.seconds);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [error, onBack, seek, togglePause, wake]);

  const progress =
    duration > 0 ? Math.min(100, (position / duration) * 100) : 0;

  return (
    <section
      ref={section}
      tabIndex={-1}
      className="player"
      aria-label={`Player: ${title}`}
      onMouseMove={wake}
    >
      {error ? (
        <div className="player__error" role="alert">
          <p className="player__error-title">This video cannot be played.</p>
          <p className="player__error-detail">{error}</p>
          <p>Press Back to return to the list.</p>
        </div>
      ) : null}
      <div
        className={`player__bar${barVisible ? '' : ' player__bar--hidden'}`}
        data-testid="player-bar"
        aria-hidden={!barVisible}
      >
        <p className="player__title">{title}</p>
        <div className="player__progress" aria-hidden="true">
          <div
            className="player__progress-fill"
            style={{ width: `${progress}%` }}
          />
        </div>
        <div className="player__row">
          <span className="player__time">
            {formatTime(position)} / {formatTime(duration)}
          </span>
          {/* Mouse shortcuts; the keyboard uses the keys listed next to them. */}
          <div className="player__buttons">
            <button
              type="button"
              tabIndex={-1}
              onClick={() => seek(-LONG_SEEK)}
            >
              −1 min
            </button>
            <button
              type="button"
              tabIndex={-1}
              onClick={() => seek(-SHORT_SEEK)}
            >
              −10 s
            </button>
            <button type="button" tabIndex={-1} onClick={togglePause}>
              {paused ? 'Play' : 'Pause'}
            </button>
            <button
              type="button"
              tabIndex={-1}
              onClick={() => seek(SHORT_SEEK)}
            >
              +10 s
            </button>
            <button type="button" tabIndex={-1} onClick={() => seek(LONG_SEEK)}>
              +1 min
            </button>
            <button type="button" tabIndex={-1} onClick={onBack}>
              Back
            </button>
          </div>
          <span className="player__hint">
            Space: play/pause · ←/→: 10 s · ↓/↑: 1 min · Esc: back
          </span>
        </div>
      </div>
      <Announcer message={announcement.message} id={announcement.id} />
    </section>
  );
}
