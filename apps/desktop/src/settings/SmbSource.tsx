import { useState, type FormEvent } from 'react';
import { Announcer } from '../Announcer';
import {
  libraryAddSmbSource,
  libraryDiscoverSmb,
  type SmbServer,
  type SmbShare,
} from '../api/library';
import { TextField } from '../input/TextField';

const EMPTY: SmbShare = {
  name: '',
  server: '',
  share: '',
  username: '',
  password: '',
};

/** Adds a share of the local network: found by a search, or typed in. */
export function SmbSource({ onAdded }: { onAdded: () => void }) {
  const [form, setForm] = useState(EMPTY);
  const [servers, setServers] = useState<SmbServer[]>([]);
  const [searching, setSearching] = useState(false);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const [error, setError] = useState({ id: 0, message: '' });

  const say = (message: string) =>
    setNotice(previous => ({ id: previous.id + 1, message }));
  const fail = (reason: unknown) =>
    setError(previous => ({ id: previous.id + 1, message: String(reason) }));
  const field = (key: keyof SmbShare) => ({
    value: form[key],
    onChange: (value: string) =>
      setForm(previous => ({ ...previous, [key]: value })),
  });

  const search = () => {
    setSearching(true);
    say('Searching for servers.');
    libraryDiscoverSmb()
      .then(found => {
        setServers(found);
        say(
          found.length === 0
            ? 'No server found. Enter its address below.'
            : `${found.length} ${found.length === 1 ? 'server' : 'servers'} found.`,
        );
      })
      .catch(fail)
      .finally(() => setSearching(false));
  };

  const add = (event: FormEvent) => {
    event.preventDefault();
    setError(previous => ({ ...previous, message: '' }));
    libraryAddSmbSource(form)
      .then(source => {
        setForm(EMPTY);
        say(`${source.name} added, scanning.`);
        onAdded();
      })
      .catch(fail);
  };

  return (
    <section aria-label="Add a network share">
      <h4>Add a network share (SMB)</h4>
      <button type="button" onClick={search} disabled={searching}>
        Search for servers
      </button>
      {servers.length > 0 && (
        <ul className="settings__sources" aria-label="Servers found">
          {servers.map(server => (
            <li key={server.name}>
              <button
                type="button"
                onClick={() => {
                  field('server').onChange(server.address);
                  say(`Server set to ${server.address}.`);
                }}
              >
                Use {server.name} ({server.address})
              </button>
            </li>
          ))}
        </ul>
      )}
      <form onSubmit={add}>
        <TextField label="Share source name" {...field('name')} />
        <TextField label="Server" {...field('server')} />
        <TextField label="Share" {...field('share')} />
        <TextField label="User name (empty for guest)" {...field('username')} />
        <TextField label="Password" kind="password" {...field('password')} />
        <button
          type="submit"
          disabled={
            !form.name.trim() || !form.server.trim() || !form.share.trim()
          }
        >
          Add share
        </button>
      </form>
      <Announcer {...notice} className="settings__status" />
      {error.message && (
        <Announcer {...error} role="alert" className="settings__error" />
      )}
    </section>
  );
}
