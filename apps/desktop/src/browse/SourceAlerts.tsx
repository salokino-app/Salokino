import { useState } from 'react';
import { Announcer } from '../Announcer';
import {
  libraryRetrySource,
  STATE_LABEL,
  STATE_TEXT,
  type SourceHealth,
} from '../api/health';

/** One notice per source that cannot be reached, with a way to try again. */
export function SourceAlerts({ sources }: { sources: SourceHealth[] }) {
  const [busy, setBusy] = useState<number>();
  const [outcome, setOutcome] = useState({ id: 0, message: '' });
  const down = sources.filter(source => source.state !== 'online');

  const say = (message: string) =>
    setOutcome(previous => ({ id: previous.id + 1, message }));

  const retry = (source: SourceHealth) => {
    setBusy(source.id);
    libraryRetrySource(source.id)
      .then(state =>
        say(
          state === 'online'
            ? `${source.name} is back online.`
            : `${source.name}: ${STATE_LABEL[state].toLowerCase()}.`,
        ),
      )
      .catch((reason: unknown) => say(String(reason)))
      .finally(() => setBusy(undefined));
  };

  return (
    <>
      {down.map(source => (
        <p key={source.id} className="source-alert">
          <span aria-hidden="true">⚠ </span>
          {source.name} {STATE_TEXT[source.state as keyof typeof STATE_TEXT]}{' '}
          <button
            data-nav-id={'retry-' + source.id}
            aria-label={`Retry ${source.name}`}
            disabled={busy === source.id}
            onClick={() => retry(source)}
          >
            Retry
          </button>
        </p>
      ))}
      <Announcer {...outcome} />
      <Announcer
        id={down.length}
        message={down
          .map(
            source =>
              `${source.name}: ${STATE_LABEL[source.state as keyof typeof STATE_LABEL].toLowerCase()}.`,
          )
          .join(' ')}
      />
    </>
  );
}
