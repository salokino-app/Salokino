import { useState } from 'react';
import { Announcer } from '../Announcer';
import { authSetPin } from '../api/auth';
import type { Profile } from '../api/profiles';
import { FormDialog, type Field } from './FormDialog';
import { NEW_PIN, sameTwice } from './pinFields';
import { RecoveryCode } from './RecoveryCode';

const CURRENT: Field = { label: 'Current PIN', kind: 'pin' };

/** The PIN that opens your own profile; for an admin, also the admin PIN. */
export function MyPin({ profile }: { profile: Profile }) {
  const [dialog, setDialog] = useState<'set' | 'remove' | null>(null);
  const [code, setCode] = useState<string | null>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(previous => ({ id: previous.id + 1, message }));

  return (
    <section aria-label="My PIN">
      <button type="button" onClick={() => setDialog('set')}>
        {profile.hasPin ? 'Change my PIN' : 'Lock my profile with a PIN'}
      </button>
      {profile.hasPin && profile.role !== 'admin' && (
        <button type="button" onClick={() => setDialog('remove')}>
          Remove my PIN
        </button>
      )}
      {dialog === 'set' && (
        <FormDialog
          title="Set my PIN"
          fields={profile.hasPin ? [CURRENT, ...NEW_PIN] : NEW_PIN}
          submitLabel="Save"
          onClose={() => setDialog(null)}
          onSubmit={async values => {
            const current = profile.hasPin ? values[0] : null;
            const [next, again] = values.slice(-2);
            const fresh = await authSetPin(
              profile.id,
              sameTwice(next, again),
              current,
            );
            announce('PIN saved.');
            setCode(fresh);
          }}
        />
      )}
      {dialog === 'remove' && (
        <FormDialog
          title="Remove my PIN"
          fields={[CURRENT]}
          submitLabel="Remove"
          onClose={() => setDialog(null)}
          onSubmit={async ([current]) => {
            await authSetPin(profile.id, null, current);
            announce('PIN removed.');
          }}
        />
      )}
      {code && <RecoveryCode code={code} onClose={() => setCode(null)} />}
      <Announcer {...notice} />
    </section>
  );
}
