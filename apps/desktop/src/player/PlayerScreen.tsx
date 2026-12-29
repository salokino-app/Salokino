import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Announcer } from '../Announcer';
import {
  onPlayerState,
  chooseNext,
  type UpNext,
  playerLoad,
  playerSeek,
  playerSnapshot,
  playerSetAudioTrack,
  playerSetSubtitleTrack,
  playerSetSubtitleStyle,
  playerSetSubtitleDelay,
  playerSubtitleSettings,
  type SubtitleSettings,
  playerStop,
  playerTogglePause,
  type PlayerState,
  type Tracks,
} from '../api/player';
import { extensionSourcePlay } from '../api/extensions';
import { formatTime, titleFromPath } from './format';
import { LONG_SEEK, SHORT_SEEK, playerAction } from './keys';
import { applyAction, describeChange, type SubtitleAction } from './subtitles';
import { TrackMenu, type TrackKind } from './TrackMenu';

const NO_TRACKS: Tracks = {
  status: 'idle',
  audio_tracks: [],
  subtitle_tracks: [],
  audio_track_id: null,
  subtitle_track_id: null,
};

/** How long the bar stays on screen after the last key or mouse move. */
export const BAR_HIDE_MS = 3000;

/**
 * Full-screen playback of one video. libmpv draws the video beneath the
 * transparent webview; this screen only draws the bar over it.
 */
export function PlayerScreen({
  path,
  title,
  fromStart = false,
  attached = false,
  source,
  onBack,
}: {
  path: string;
  title: string;
  fromStart?: boolean;
  attached?: boolean;
  /** An item of a content source, resolved and loaded by Rust. */
  source?: { extension: string; item: string };
  onBack: (message?: string) => void;
}) {
  const [currentTitle, setCurrentTitle] = useState(title);
  const [next, setNext] = useState<UpNext | null>(null);
  const playNow = useRef<HTMLButtonElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const [paused, setPaused] = useState(false);
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(0);
  const [error, setError] = useState('');
  const [bar, setBar] = useState({ visible: true, activity: 0 });
  const barVisible = bar.visible;
  const [tracks, setTracks] = useState<Tracks>(NO_TRACKS);
  const [menuOpen, setMenuOpen] = useState(false);
  const [subtitles, setSubtitles] = useState<SubtitleSettings>();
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
    let started = attached;
    let stopped = false;
    // The next episode already announced: countdown updates repeat it.
    let upNext: string | undefined;
    // The key of a source item is not a name to show.
    const shownTitle = (value: string) =>
      value.startsWith('extension:') ? title : titleFromPath(value);
    const apply = (state: PlayerState) => {
      switch (state.name) {
        case 'playing-item':
          started = false;
          setError('');
          setCurrentTitle(shownTitle(state.value));
          setNext(null);
          upNext = undefined;
          setPosition(0);
          setDuration(0);
          position$.current = duration$.current = 0;
          announce(`Playing ${shownTitle(state.value)}`);
          section.current?.focus();
          break;
        case 'up-next':
          setNext(state.value);
          if (state.value && state.value.path !== upNext)
            announce(
              `Next episode in 10 seconds. ${titleFromPath(state.value.path)}. Play now or cancel.`,
            );
          upNext = state.value?.path;
          break;
        case 'returned':
          stopped = true;
          onBack(state.value);
          break;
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
        case 'tracks':
          setTracks(state.value);
          // The menu lists tracks of the file that is playing.
          if (state.value.status !== 'ready') setMenuOpen(false);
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
        if (attached) {
          const snapshot = await playerSnapshot();
          if (cancelled) return;
          if (!snapshot.some(state => state.name === 'playing-item')) {
            stopped = true;
            onBack();
            return;
          }
          snapshot.forEach(apply);
          started = true;
          return;
        }
        if (source) {
          const credit = await extensionSourcePlay(
            source.extension,
            source.item,
          );
          announce(credit.text);
        } else if (fromStart) await playerLoad(path, true);
        else await playerLoad(path);
        if (!cancelled) announce(`Playing ${title}`);
      })
      .catch((reason: unknown) => {
        if (!cancelled) setError(String(reason));
      });
    return () => {
      cancelled = true;
      unlisten.then(stop => stop());
      if (!stopped && !attached) void playerStop().catch(() => {});
    };
  }, [path, title, announce, fromStart, attached, source, onBack]);

  // The list button that opened the player is gone: without this, focus falls
  // back to the page and screen readers lose their place.
  useEffect(() => {
    section.current?.focus();
  }, []);

  // The focused menu item is removed with the menu: give focus back to the
  // screen so that keys and screen readers keep their place.
  useEffect(() => {
    if (!menuOpen) section.current?.focus();
  }, [menuOpen]);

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
    if (paused || error || menuOpen || !bar.visible) return;
    const timer = setTimeout(
      () => setBar(current => ({ ...current, visible: false })),
      BAR_HIDE_MS,
    );
    return () => clearTimeout(timer);
  }, [paused, error, menuOpen, bar]);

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

  const candidate = next?.path;
  useEffect(() => {
    if (candidate) playNow.current?.focus();
  }, [candidate]);

  const decide = useCallback(
    (play: boolean) => {
      if (!next) return;
      void chooseNext(next.session, play).catch((reason: unknown) =>
        setError(String(reason)),
      );
      if (!play) {
        announce('Autoplay cancelled.');
        section.current?.focus();
      }
    },
    [next, announce],
  );

  const leave = useCallback(() => {
    if (attached)
      void playerStop().catch((reason: unknown) => setError(String(reason)));
    else onBack();
  }, [attached, onBack]);

  const togglePause = useCallback(
    () => void playerTogglePause().catch(console.error),
    [],
  );

  const openMenu = useCallback(() => {
    if (tracks.status === 'ready') {
      setMenuOpen(true);
      // Without them the menu only lists the tracks.
      playerSubtitleSettings().then(setSubtitles).catch(console.error);
    } else announce('Audio and subtitles are not available yet');
  }, [tracks.status, announce]);

  // Changes the track without restarting playback. mpv then reports the new
  // selection through the `tracks` state.
  const chooseTrack = useCallback(
    (kind: TrackKind, id: string | null, label: string) => {
      const change =
        kind === 'audio'
          ? playerSetAudioTrack(id ?? '')
          : playerSetSubtitleTrack(id);
      change
        .then(() =>
          announce(
            kind === 'audio' ? `Audio: ${label}` : `Subtitles: ${label}`,
          ),
        )
        .catch((reason: unknown) => {
          console.error(reason);
          announce(
            `Could not change the ${kind === 'audio' ? 'audio track' : 'subtitles'}`,
          );
        });
    },
    [announce],
  );

  const changeSubtitles = useCallback(
    (action: SubtitleAction) => {
      if (!subtitles) return;
      const change = applyAction(subtitles, action);
      ('style' in change
        ? playerSetSubtitleStyle(change.style)
        : playerSetSubtitleDelay(change.delayMs)
      )
        .then(updated => {
          setSubtitles(updated);
          announce(describeChange(action, updated));
        })
        .catch((reason: unknown) => {
          console.error(reason);
          announce('Could not change the subtitle appearance');
        });
    },
    [subtitles, announce],
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // While the menu is open it handles its own keys.
      if (menuOpen) return;
      // Shortcuts of the browser or the system (Alt+Left, Ctrl+Up) are not ours.
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      const target = event.target;
      // Keys typed in a form or a dialog belong to it, not to the player.
      if (target instanceof HTMLElement && target.closest('input, dialog'))
        return;
      if (next) {
        const action = playerAction(event.key);
        if (!action) return;
        event.preventDefault();
        if (event.repeat) return;
        if (action.type === 'back') decide(false);
        else if (action.type === 'toggle-pause')
          decide(document.activeElement !== cancel.current);
        else
          (document.activeElement === cancel.current
            ? playNow
            : cancel
          ).current?.focus();
        return;
      }
      const action = playerAction(event.key);
      if (!action) return;
      event.preventDefault();
      wake();
      // Holding a key repeats it: only seeking should follow.
      if (event.repeat && action.type !== 'seek') return;
      if (action.type === 'back') leave();
      else if (error) return;
      else if (action.type === 'tracks') openMenu();
      else if (action.type === 'toggle-pause') togglePause();
      else seek(action.seconds);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [error, menuOpen, leave, openMenu, seek, togglePause, wake, next, decide]);

  const progress =
    duration > 0 ? Math.min(100, (position / duration) * 100) : 0;

  return (
    <section
      ref={section}
      tabIndex={-1}
      className="player"
      aria-label={`Player: ${currentTitle}`}
      onMouseMove={wake}
    >
      {next && (
        <aside className="player__next" aria-label="Up next">
          <h2>{titleFromPath(next.path)}</h2>
          <p>Next episode in {next.seconds} s</p>
          <button ref={playNow} onClick={() => decide(true)}>
            Play now
          </button>
          <button ref={cancel} onClick={() => decide(false)}>
            Cancel
          </button>
        </aside>
      )}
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
        <p className="player__title">{currentTitle}</p>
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
            <button type="button" tabIndex={-1} onClick={openMenu}>
              Audio and subtitles
            </button>
            <button type="button" tabIndex={-1} onClick={leave}>
              Back
            </button>
          </div>
          <span className="player__hint">
            Space: play/pause · ←/→: 10 s · ↓/↑: 1 min · T: audio and subtitles
            · Esc: back
          </span>
        </div>
      </div>
      {menuOpen ? (
        <TrackMenu
          tracks={tracks}
          subtitles={subtitles}
          onChoose={chooseTrack}
          onStyle={changeSubtitles}
          onClose={() => setMenuOpen(false)}
        />
      ) : null}
      <Announcer message={announcement.message} id={announcement.id} />
    </section>
  );
}
