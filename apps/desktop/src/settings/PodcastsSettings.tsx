import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  podcastList,
  podcastRefresh,
  podcastSubscribe,
  podcastUnsubscribe,
  type Podcast,
} from '../api/podcasts';
import { errorMessage } from '../api/secrets';
import { TextField } from '../input/TextField';
import { useNotice } from '../lists/useNotice';
import { FormDialog } from './FormDialog';

/** The podcast subscriptions, shared by every profile. */
export function PodcastsSettings() {
  const [shows, setShows] = useState<Podcast[]>([]);
  const [address, setAddress] = useState('');
  const [removing, setRemoving] = useState<Podcast | null>(null);
  const [busy, setBusy] = useState(false);
  const { notice, announce, fail } = useNotice();

  const refresh = useCallback(() => {
    podcastList()
      .then(next => setShows(next ?? []))
      .catch(fail);
  }, [fail]);
  useEffect(refresh, [refresh]);

  /** Runs one network action at a time, then reads the list again. */
  const run = (action: () => Promise<unknown>, done: string) => {
    if (busy) return;
    setBusy(true);
    action()
      .then(
        () => announce(done),
        (reason: unknown) => announce(errorMessage(reason)),
      )
      .finally(() => {
        setBusy(false);
        refresh();
      });
  };

  return (
    <section aria-label="Podcast settings">
      <h3>Podcasts</h3>
      <TextField
        id="podcast-address"
        label="Feed address"
        value={address}
        onChange={setAddress}
      />
      <button
        type="button"
        aria-disabled={busy}
        onClick={() =>
          run(async () => {
            await podcastSubscribe(address);
            setAddress('');
          }, 'Subscribed.')
        }
      >
        Subscribe
      </button>
      {busy && <p>Contacting the feed…</p>}
      <ul className="settings__sources">
        {shows.map(show => (
          <li key={show.id}>
            <strong>{show.title}</strong>
            <button
              type="button"
              aria-disabled={busy}
              aria-label={`Refresh ${show.title}`}
              onClick={() =>
                run(
                  () => podcastRefresh(show.id),
                  `${show.title}: episodes updated.`,
                )
              }
            >
              Refresh
            </button>
            <button
              type="button"
              aria-label={`Remove the subscription to ${show.title}`}
              onClick={() => setRemoving(show)}
            >
              Remove
            </button>
          </li>
        ))}
      </ul>
      {removing && (
        <FormDialog
          title={`Remove ${removing.title}?`}
          description="Its episodes leave the library for every profile."
          submitLabel="Remove"
          onClose={() => setRemoving(null)}
          onSubmit={async () => {
            await podcastUnsubscribe(removing.id);
            announce(`${removing.title} removed.`);
            refresh();
          }}
        />
      )}
      <Announcer {...notice} />
    </section>
  );
}
