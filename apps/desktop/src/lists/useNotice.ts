import { useCallback, useState } from 'react';
import { errorMessage } from '../api/secrets';

/** Outcomes for an `Announcer`, shown and spoken. */
export function useNotice() {
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = useCallback(
    (message: string) =>
      setNotice(previous => ({ id: previous.id + 1, message })),
    [],
  );
  const fail = useCallback(
    (reason: unknown) => announce(errorMessage(reason)),
    [announce],
  );
  return { notice, announce, fail };
}
