import { useEffect, useRef, useState } from 'react';
import { musicLyrics, type Lyrics as Found } from '../api/music';
import './music.css';

/**
 * Lyrics of the track playing. Nothing is announced and the text never takes
 * the focus; timed lines follow the position, plain ones scroll with buttons.
 */
export function Lyrics({
  trackId,
  position,
}: {
  trackId: number;
  position: number;
}) {
  const [result, setResult] = useState<{ id: number; lyrics: Found | null }>();
  const [shown, setShown] = useState(true);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let active = true;
    musicLyrics(trackId)
      .then(lyrics => {
        if (active) setResult({ id: trackId, lyrics: lyrics ?? null });
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [trackId]);

  const lyrics = result?.id === trackId ? result.lyrics : null;
  const current =
    lyrics?.kind === 'synced'
      ? lyrics.lines.findLastIndex(line => line.ms <= position * 1000)
      : -1;

  useEffect(() => {
    const element = box.current;
    const line = element?.querySelector<HTMLElement>('[aria-current]');
    if (!shown || current < 0 || !element || !line) return;
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)');
    element.scrollTo?.({
      top: line.offsetTop - element.clientHeight / 2,
      behavior: reduced?.matches ? 'auto' : 'smooth',
    });
  }, [current, shown]);

  if (!lyrics) return null;
  const scroll = (direction: number) =>
    box.current?.scrollBy?.({
      top: (direction * box.current.clientHeight) / 2,
    });
  return (
    <div>
      <div className="filters">
        <button
          data-nav-id="lyrics-toggle"
          aria-pressed={shown}
          onClick={() => setShown(!shown)}
        >
          Lyrics: {shown ? 'shown' : 'hidden'}
        </button>
        {shown && lyrics.kind === 'plain' && (
          <>
            <button data-nav-id="lyrics-up" onClick={() => scroll(-1)}>
              Scroll lyrics up
            </button>
            <button data-nav-id="lyrics-down" onClick={() => scroll(1)}>
              Scroll lyrics down
            </button>
          </>
        )}
      </div>
      {shown && (
        <div
          ref={box}
          className="lyrics"
          role="group"
          aria-label="Lyrics"
          tabIndex={-1}
        >
          {lyrics.kind === 'synced'
            ? lyrics.lines.map((line, index) => (
                <p
                  key={index}
                  aria-current={index === current ? 'true' : undefined}
                >
                  {line.text || '♪'}
                </p>
              ))
            : lyrics.lines.map((line, index) => (
                <p key={index}>{line || '\u00a0'}</p>
              ))}
        </div>
      )}
    </div>
  );
}
