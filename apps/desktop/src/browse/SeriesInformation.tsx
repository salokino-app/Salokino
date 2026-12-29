import { useEffect, useState } from 'react';
import { extensionSeriesInfo, type SeriesInfo } from '../api/extensions';
import { Picture } from './Widgets';

/**
 * What the installed information provider adds about an episode. A summary the
 * library already has, recognised or corrected, stays the one shown.
 */
export function SeriesInformation({
  path,
  hasSummary,
}: {
  path: string;
  hasSummary: boolean;
}) {
  const [answer, setAnswer] = useState<{
    info: SeriesInfo | null;
    error: string | null;
  }>();
  useEffect(() => {
    let mounted = true;
    void Promise.resolve(extensionSeriesInfo(path))
      .then(next => {
        if (mounted) setAnswer(next);
      })
      .catch(console.error);
    return () => {
      mounted = false;
    };
  }, [path]);
  const info = answer?.info;
  if (!info) return answer?.error ? <p role="status">{answer.error}</p> : null;
  return (
    <section className="series-information" aria-label="Series information">
      <h2>About {info.title}</h2>
      {info.artworkUrl && (
        <Picture id={info.extension} url={info.artworkUrl} alt="" />
      )}
      {!hasSummary && info.summary && <p>{info.summary}</p>}
      {info.episodeTitle && (
        <p>
          This episode: <strong>{info.episodeTitle}</strong>.{' '}
          {info.episodeSummary}
        </p>
      )}
      {info.cast.length > 0 && <p>Cast: {info.cast.join(', ')}.</p>}
      <p>
        {info.attribution}
        {info.attributionUrl && `: ${info.attributionUrl}`}
      </p>
      {answer.error && <p role="status">{answer.error}</p>}
    </section>
  );
}
