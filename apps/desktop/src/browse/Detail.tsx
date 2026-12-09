import type { BrowseItem } from "../api/browse";
import { Artwork } from "./Tiles";

export function Detail({ item, catalog, season, onSeason, onPlay, onBack }: {
  item: BrowseItem; catalog: BrowseItem[]; season: number | null;
  onSeason: (season: number) => void; onPlay: (item: BrowseItem) => void; onBack: () => void;
}) {
  const episodes = item.seriesId ? catalog.filter(e => e.seriesId === item.seriesId)
    .sort((a,b) => (a.season ?? 0)-(b.season ?? 0) || (a.episode ?? 0)-(b.episode ?? 0) || a.id-b.id) : [];
  const seasons = [...new Set(episodes.flatMap(e => e.season === null ? [] : [e.season]))];
  const selected = season !== null && seasons.includes(season) ? season : seasons[0];
  const row = episodes.filter(e => e.season === selected);
  const first = row[0] ?? item;
  return <>
    <div className="detail-intro">
      <Artwork item={item} />
      <div>
        <h1>{item.series || item.title}</h1>
        <p>{[item.year, ...item.genres, item.source].filter(Boolean).join(" · ")}</p>
        <p>{item.seriesId ? item.seriesSummary : item.summary}</p>
        <button data-nav-id="play" onClick={() => onPlay(first)}>{item.seriesId ? "Play episode " + first.episode : "Play"}</button>
        <button data-nav-id="back" onClick={onBack}>Back</button>
      </div>
    </div>
    {item.seriesId && <>
      <h2>Seasons</h2>
      <div className="filters">{seasons.map(n => <button key={n} data-nav-id={"season-" + n}
        aria-pressed={n === selected} onFocus={() => onSeason(n)}
        onClick={() => { onSeason(n); document.querySelector<HTMLElement>(".episodes button")?.focus(); }}>
        Season {n}
      </button>)}</div>
      <h2>Episodes</h2>
      <div className="poster-row episodes">{row.map(e => <button key={e.id} data-nav-id={"episode-" + e.id}
        onClick={() => onPlay(e)}><strong>{e.title}</strong>{e.summary && <span>{e.summary}</span>}</button>)}</div>
    </>}
  </>;
}
