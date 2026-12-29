import type { BrowseItem } from '../api/browse';
import type { SourceHealth } from '../api/health';
import type { Progress } from '../api/watch';
import { ItemActions } from '../lists/ItemActions';
import { useState } from 'react';
import { formatTime } from '../player/format';
import { resumeSeconds } from './useWatch';
import { SourceAlerts } from './SourceAlerts';
import { Artwork } from './Tiles';
import { SeriesInformation } from './SeriesInformation';

export function Detail({
  item,
  source,
  catalog,
  season,
  progress,
  recent,
  onSeason,
  onPlay,
  onBack,
  onCorrect,
}: {
  item: BrowseItem;
  source?: SourceHealth;
  catalog: BrowseItem[];
  season: number | null;
  progress: Map<string, Progress>;
  recent: string[];
  onSeason: (season: number) => void;
  onPlay: (item: BrowseItem, fromStart?: boolean) => void;
  onBack: () => void;
  /** Offered to admins. */
  onCorrect?: (item: BrowseItem) => void;
}) {
  const episodes = item.seriesId
    ? catalog
        .filter(e => e.seriesId === item.seriesId)
        .toSorted(
          (a, b) =>
            (a.season ?? 0) - (b.season ?? 0) ||
            (a.episode ?? 0) - (b.episode ?? 0) ||
            a.id - b.id,
        )
    : [];
  const seasons = [
    ...new Set(episodes.flatMap(e => (e.season === null ? [] : [e.season]))),
  ];
  const selected =
    season !== null && seasons.includes(season) ? season : seasons[0];
  const row = episodes.filter(e => e.season === selected);
  // A series offers its latest episode in progress, then the first not yet watched.
  const target = !item.seriesId
    ? item
    : (recent.map(path => episodes.find(e => e.path === path)).find(Boolean) ??
      episodes.find(e => !progress.get(e.path)?.finished) ??
      episodes[0] ??
      item);
  // The episode focused last, which the list buttons act on.
  const [focused, setFocused] = useState<BrowseItem>();
  const picked = focused?.seriesId === item.seriesId ? focused : undefined;
  const saved = progress.get(target.path);
  const resume = saved && !saved.finished ? saved : undefined;
  const unavailable = saved?.available === false;
  const name = item.seriesId ? 'episode ' + target.episode : '';
  return (
    <>
      <div className="detail-intro">
        <Artwork item={item} />
        <div>
          <h1>{item.series || item.title}</h1>
          <p>
            {[item.year, ...item.genres, item.source]
              .filter(Boolean)
              .join(' · ')}
          </p>
          <p>{item.seriesId ? item.seriesSummary : item.summary}</p>
          {resume ? (
            <>
              <button
                data-nav-id="play"
                disabled={unavailable}
                onClick={() => onPlay(target)}
              >
                {item.seriesId ? `Resume ${name} from` : 'Resume from'}{' '}
                {formatTime(resumeSeconds(resume))}
              </button>
              <button
                data-nav-id="play-start"
                disabled={unavailable}
                onClick={() => onPlay(target, true)}
              >
                {item.seriesId ? `Play ${name} from start` : 'Play from start'}
              </button>
            </>
          ) : (
            <button
              data-nav-id="play"
              disabled={unavailable}
              onClick={() => onPlay(target)}
            >
              {item.seriesId ? 'Play ' + name : 'Play'}
            </button>
          )}
          {source && <SourceAlerts sources={[source]} />}
          {saved?.finished && <span>Watched</span>}
          {unavailable && <span>Source unavailable</span>}
          {(picked ?? target).provenance && (
            <p>{(picked ?? target).provenance}</p>
          )}
          <ItemActions item={item} target={picked ?? target} />
          {onCorrect && (
            <button
              data-nav-id="correct"
              onClick={() => onCorrect(picked ?? target)}
            >
              {item.seriesId
                ? `Correct information of episode ${(picked ?? target).episode}`
                : 'Correct information'}
            </button>
          )}
          <button data-nav-id="back" onClick={onBack}>
            Back
          </button>
        </div>
      </div>
      <SeriesInformation
        key={target.path}
        path={target.path}
        hasSummary={!!(item.seriesId ? item.seriesSummary : item.summary)}
      />
      {item.seriesId && (
        <>
          <h2>Seasons</h2>
          <div className="filters">
            {seasons.map(n => (
              <button
                key={n}
                data-nav-id={'season-' + n}
                data-label={`Season ${n}`}
                aria-pressed={n === selected}
                onFocus={() => onSeason(n)}
                onClick={() => {
                  onSeason(n);
                  document
                    .querySelector<HTMLElement>('.episodes button')
                    ?.focus();
                }}
              >
                Season {n}
              </button>
            ))}
          </div>
          <h2>Episodes</h2>
          <div className="poster-row episodes">
            {row.map(e => {
              const entry = progress.get(e.path);
              return (
                <button
                  key={e.id}
                  data-nav-id={'episode-' + e.id}
                  disabled={entry?.available === false}
                  onFocus={() => setFocused(e)}
                  onClick={() => onPlay(e)}
                >
                  <strong>{e.title}</strong>
                  {e.summary && <span>{e.summary}</span>}
                  {entry && (
                    <span>
                      {entry.finished
                        ? 'Watched'
                        : 'Resume from ' + formatTime(resumeSeconds(entry))}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </>
      )}
    </>
  );
}
