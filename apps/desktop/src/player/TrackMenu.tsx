import { useEffect, useRef, useState } from 'react';
import type { Tracks } from '../api/player';
import { menuAction } from './keys';

export type TrackKind = 'audio' | 'subtitle';
type Item = {
  kind: TrackKind;
  id: string | null;
  label: string;
  checked: boolean;
};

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
 * Audio and subtitle choices, driven by the keyboard only: Up and Down move,
 * Enter chooses, Escape closes. The focused item gets DOM focus so that it is
 * visible and read by screen readers.
 */
export function TrackMenu({
  tracks,
  onChoose,
  onClose,
}: {
  tracks: Tracks;
  onChoose: (kind: TrackKind, id: string | null, label: string) => void;
  onClose: () => void;
}) {
  const items = menuItems(tracks);
  const [index, setIndex] = useState(() =>
    Math.max(
      0,
      items.findIndex(i => i.checked),
    ),
  );
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const current = Math.min(index, items.length - 1);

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
        if (item) onChoose(item.kind, item.id, item.label);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  const group = (kind: TrackKind, title: string) => (
    <div role="group" aria-label={title} className="track-menu__group">
      <p className="track-menu__title" aria-hidden="true">
        {title}
      </p>
      {items.map((item, i) =>
        item.kind === kind ? (
          <button
            key={`${kind}-${item.id ?? 'off'}`}
            ref={element => {
              refs.current[i] = element;
            }}
            type="button"
            role="menuitemradio"
            aria-checked={item.checked}
            tabIndex={i === current ? 0 : -1}
            className="track-menu__item"
            onClick={() => {
              setIndex(i);
              onChoose(item.kind, item.id, item.label);
            }}
          >
            <span aria-hidden="true">{item.checked ? '● ' : '○ '}</span>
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
      <p className="track-menu__hint">↑/↓: move · Enter: choose · Esc: close</p>
    </div>
  );
}
