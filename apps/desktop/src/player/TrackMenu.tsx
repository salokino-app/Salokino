import { useEffect, useRef, useState } from 'react';
import type { SubtitleSettings, Tracks } from '../api/player';
import { menuAction } from './keys';
import { subtitleEntries, type SubtitleAction } from './subtitles';

export type TrackKind = 'audio' | 'subtitle';
type Item = {
  kind: TrackKind;
  id: string | null;
  label: string;
  checked: boolean;
};
type Entry = Item | { kind: 'style'; action: SubtitleAction; label: string };

/** Flat list of choices: the audio tracks, then "Off" and the subtitles. */
export function menuItems(tracks: Tracks): Item[] {
  return [
    ...tracks.audio_tracks.map(track => ({
      kind: 'audio' as const,
      id: track.id,
      label: track.label,
      checked: track.id === tracks.audio_track_id,
    })),
    {
      kind: 'subtitle' as const,
      id: null,
      label: 'Off',
      checked: tracks.subtitle_track_id === null,
    },
    ...tracks.subtitle_tracks.map(track => ({
      kind: 'subtitle' as const,
      id: track.id,
      label: track.label,
      checked: track.id === tracks.subtitle_track_id,
    })),
  ];
}

/**
 * Audio and subtitle choices and the subtitle appearance, driven by the keyboard only: Up and Down move,
 * Enter chooses, Escape closes. The focused item gets DOM focus so that it is
 * visible and read by screen readers.
 */
export function TrackMenu({
  tracks,
  subtitles,
  onChoose,
  onStyle,
  onClose,
}: {
  tracks: Tracks;
  /** Absent until Rust has answered: the appearance entries are then hidden. */
  subtitles?: SubtitleSettings;
  onChoose: (kind: TrackKind, id: string | null, label: string) => void;
  onStyle?: (action: SubtitleAction) => void;
  onClose: () => void;
}) {
  const items: Entry[] = [
    ...menuItems(tracks),
    ...(subtitles
      ? subtitleEntries(subtitles).map(e => ({ ...e, kind: 'style' as const }))
      : []),
  ];
  const [index, setIndex] = useState(() =>
    Math.max(
      0,
      items.findIndex(i => i.kind !== 'style' && i.checked),
    ),
  );
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const current = Math.min(index, items.length - 1);

  const activate = (item: Entry) => {
    if (item.kind === 'style') onStyle?.(item.action);
    else onChoose(item.kind, item.id, item.label);
  };

  useEffect(() => {
    refs.current[current]?.focus();
  }, [current]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // Shortcuts of the browser or the system (Ctrl+T, Alt+Enter) are not ours.
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      const action = menuAction(event.key);
      if (!action) return;
      event.preventDefault();
      // Holding Enter must not choose (and announce) again and again.
      if (event.repeat && action.type !== 'move') return;
      if (action.type === 'close') onClose();
      else if (action.type === 'move') {
        setIndex(
          i =>
            (Math.min(i, items.length - 1) + action.step + items.length) %
            items.length,
        );
      } else {
        const item = items[current];
        if (item) activate(item);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const group = (kind: Entry['kind'], title: string) => (
    <div role="group" aria-label={title} className="track-menu__group">
      <p className="track-menu__title" aria-hidden="true">
        {title}
      </p>
      {items.map((item, i) =>
        item.kind === kind ? (
          <button
            key={
              item.kind === 'style'
                ? item.action
                : `${item.kind}-${item.id ?? 'off'}`
            }
            ref={element => {
              refs.current[i] = element;
            }}
            type="button"
            role={item.kind === 'style' ? 'menuitem' : 'menuitemradio'}
            aria-checked={item.kind === 'style' ? undefined : item.checked}
            tabIndex={i === current ? 0 : -1}
            className="track-menu__item"
            onClick={() => {
              setIndex(i);
              activate(item);
            }}
          >
            {item.kind !== 'style' && (
              <span aria-hidden="true">{item.checked ? '● ' : '○ '}</span>
            )}
            {item.label}
          </button>
        ) : null,
      )}
    </div>
  );

  return (
    <div role="menu" aria-label="Audio and subtitles" className="track-menu">
      {group('audio', 'Audio')}
      {group('subtitle', 'Subtitles')}
      {subtitles && group('style', 'Subtitle appearance')}
      <p className="track-menu__hint">↑/↓: move · Enter: choose · Esc: close</p>
    </div>
  );
}
