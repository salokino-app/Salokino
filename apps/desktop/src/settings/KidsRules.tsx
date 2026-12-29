import { useState } from 'react';
import {
  AGE_LEVELS,
  ageLabel,
  parentalRemove,
  parentalSet,
} from '../api/parental';
import type { Profile } from '../api/profiles';
import { FormDialog } from './FormDialog';
import { sameTwice } from './pinFields';

/** The parental rules of one viewer profile. */
export function KidsRules({
  profile,
  onDone,
  onFail,
  onClose,
}: {
  profile: Profile;
  onDone: (message: string) => void;
  onFail: (reason: unknown) => void;
  onClose: () => void;
}) {
  const rules = profile.parental;
  const [age, setAge] = useState(rules?.maxAgeRating ?? 7);
  const [explicit, setExplicit] = useState(rules?.allowExplicit ?? false);
  const keep = rules ? ', empty to keep it' : '';

  return (
    <FormDialog
      title={`Kids rules for ${profile.name}`}
      description="Titles above the age level and unrated titles are hidden. The parental PIN is needed to leave this profile."
      fields={[
        { label: `Parental PIN (4 digits${keep})`, kind: 'pin' },
        { label: 'Repeat the parental PIN', kind: 'pin' },
      ]}
      submitLabel="Save"
      onClose={onClose}
      onSubmit={async ([pin, repeat]) => {
        await parentalSet(
          profile.id,
          age,
          explicit,
          sameTwice(pin, repeat) || null,
        );
        onDone(`Kids rules of ${profile.name} saved.`);
      }}
      extra={
        rules
          ? {
              label: 'Remove kids rules',
              onClick: () =>
                void parentalRemove(profile.id)
                  .then(() =>
                    onDone(`${profile.name} is no longer a kids profile.`),
                  )
                  .catch(onFail),
            }
          : undefined
      }
    >
      <div role="group" aria-label="Highest age level">
        {AGE_LEVELS.map(level => (
          <button
            key={level}
            type="button"
            aria-pressed={level === age}
            onClick={() => setAge(level)}
          >
            {level === age ? '✓ ' : ''}
            {ageLabel(level)}
          </button>
        ))}
      </div>
      <button type="button" onClick={() => setExplicit(!explicit)}>
        Explicit music and podcasts: {explicit ? 'allowed' : 'hidden'}
      </button>
    </FormDialog>
  );
}
