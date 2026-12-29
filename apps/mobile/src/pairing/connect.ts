/**
 * Finds the paired TV again: discovery by its TLS name, then a request that
 * only succeeds with the pinned certificate. The token is never sent anywhere
 * else.
 */
import { discover, type Failure } from '../discovery/nsd';
import { tvsFrom, type Tv } from '../discovery/tv';
import type { Pairing } from '../secureStorage';
import { errorCode, tls } from './tls';

export type Connection =
  | { status: 'connected'; tv: Tv }
  | { status: 'revoked' }
  | { status: 'certificate' }
  | { status: 'unreachable'; reason: Failure | 'not_found' };

export const SEARCH_MS = 10_000;

/** Reports one result, unless the returned function cancels the search first. */
export function connect(
  pairing: Pairing,
  onResult: (result: Connection) => void,
): () => void {
  let done = false;
  let mismatch = false;
  const tried = new Set<string>();
  let stop: (() => void) | undefined;
  const finish = (result: Connection) => {
    if (done) return;
    done = true;
    clearTimeout(timer);
    stop?.();
    onResult(result);
  };
  const timer = setTimeout(
    () =>
      finish(
        mismatch
          ? { status: 'certificate' }
          : { status: 'unreachable', reason: 'not_found' },
      ),
    SEARCH_MS,
  );

  async function attempt(tv: Tv) {
    try {
      const { status } = await tls.request(
        tv,
        pairing.certificateFingerprint,
        'GET',
        '/api/v1/state',
        pairing.deviceToken,
        null,
      );
      if (status === 200) finish({ status: 'connected', tv });
      else if (status === 401) finish({ status: 'revoked' });
    } catch (error) {
      // Anyone can advertise this name: keep looking for the right one.
      if (errorCode(error) === 'certificate') mismatch = true;
    }
  }

  stop = discover(update => {
    if ('failure' in update) {
      finish({ status: 'unreachable', reason: update.failure });
      return;
    }
    for (const tv of tvsFrom(update.services)) {
      const key = `${tv.address}:${tv.port}`;
      if (tv.host !== pairing.tlsName || tried.has(key)) continue;
      tried.add(key);
      void attempt(tv);
    }
  });
  // A failure reported while starting finished before `stop` was known.
  if (done) stop();
  return () => {
    done = true;
    clearTimeout(timer);
    stop?.();
  };
}
