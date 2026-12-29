import { useState } from 'react';
import { Announcer } from '../Announcer';
import { libraryRetrySource } from '../api/health';
import { sourceDeleteCredential, sourceSetCredential } from '../api/secrets';
import type { Source } from '../api/library';
import { FormDialog } from './FormDialog';

/** Replaces or deletes the saved login of a source. */
export function SourceCredential({
  source,
  onChanged,
}: {
  source: Source;
  onChanged: () => void;
}) {
  const [dialog, setDialog] = useState<'replace' | 'delete' | null>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const done = (message: string) => {
    setNotice(previous => ({ id: previous.id + 1, message }));
    onChanged();
  };

  return (
    <>
      {source.hasCredential && (
        <>
          <button
            type="button"
            aria-label={`Replace the login of ${source.name}`}
            onClick={() => setDialog('replace')}
          >
            Replace login
          </button>
          <button
            type="button"
            aria-label={`Delete the login of ${source.name}`}
            onClick={() => setDialog('delete')}
          >
            Delete login
          </button>
        </>
      )}
      {dialog === 'replace' && (
        <FormDialog
          title={`New login for ${source.name}`}
          fields={[
            { label: 'User name' },
            { label: 'Password', kind: 'password' },
            { label: 'Domain (optional)' },
          ]}
          submitLabel="Save"
          onClose={() => setDialog(null)}
          onSubmit={async ([username, password, domain]) => {
            await sourceSetCredential(source.id, username, password, domain);
            done(`Login of ${source.name} replaced.`);
            void libraryRetrySource(source.id).catch(console.error);
          }}
        />
      )}
      {dialog === 'delete' && (
        <FormDialog
          title={`Delete the login of ${source.name}?`}
          submitLabel="Delete"
          onClose={() => setDialog(null)}
          onSubmit={async () => {
            await sourceDeleteCredential(source.id);
            done(`Login of ${source.name} deleted.`);
          }}
        />
      )}
      {(source.hasCredential || notice.message) && (
        <Announcer {...notice} className="settings__status" />
      )}
    </>
  );
}
