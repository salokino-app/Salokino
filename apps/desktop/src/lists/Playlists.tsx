import { useCallback, useEffect, useRef, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  playlistCreate,
  playlistDelete,
  playlistEntries,
  playlistMoveEntry,
  playlistRemoveEntry,
  playlistRename,
  playlistsList,
  type ListItem,
  type Playlist,
  type PlaylistEntry,
} from '../api/lists';
import { queuePlayPlaylist, type Selection } from '../api/queue';
import { focusElement } from '../nav/focus';
import { BACK_KEYS } from '../nav/spatial';
import { FormDialog } from '../settings/FormDialog';
import { itemName, MediaRow } from './MediaRow';
import { useNotice } from './useNotice';

const count = (n: number, one: string, many: string) =>
  `${n} ${n === 1 ? one : many}`;

function describe({ queued, skipped, videos }: Selection) {
  const parts = [`Playing ${count(queued, 'entry', 'entries')}.`];
  if (skipped)
    parts.push(`${skipped} skipped: missing, restricted or unavailable.`);
  if (videos)
    parts.push(`${count(videos, 'video', 'videos')} not added to the queue.`);
  return parts.join(' ');
}

type Dialog =
  | { type: 'new' }
  | { type: 'rename' | 'delete'; playlist: Playlist }
  | null;

export function Playlists({ onPlay }: { onPlay: (item: ListItem) => void }) {
  const [playlists, setPlaylists] = useState<Playlist[]>();
  const [open, setOpen] = useState<Playlist | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const { notice, announce, fail } = useNotice();
  const refresh = useCallback(() => {
    playlistsList().then(setPlaylists).catch(fail);
  }, [fail]);
  useEffect(refresh, [refresh]);
  const done = (message: string) => {
    announce(message);
    refresh();
  };

  if (open)
    return (
      <Entries
        playlist={open}
        onPlay={onPlay}
        onClose={() => {
          setOpen(null);
          refresh();
        }}
      />
    );
  return (
    <section aria-label="Playlists">
      <button
        data-nav-id="new-playlist"
        onClick={() => setDialog({ type: 'new' })}
      >
        New playlist
      </button>
      {playlists?.length === 0 && <p>No playlists yet.</p>}
      <ul className="media-list">
        {playlists?.map(playlist => (
          <li key={playlist.id}>
            <button
              data-nav-id={'playlist-' + playlist.id}
              onClick={() => setOpen(playlist)}
            >
              {playlist.name}, {playlist.entries}{' '}
              {playlist.entries === 1 ? 'entry' : 'entries'}
            </button>
            <button
              data-nav-id={'rename-' + playlist.id}
              aria-label={`Rename ${playlist.name}`}
              onClick={() => setDialog({ type: 'rename', playlist })}
            >
              Rename
            </button>
            <button
              data-nav-id={'delete-' + playlist.id}
              aria-label={`Delete ${playlist.name}`}
              onClick={() => setDialog({ type: 'delete', playlist })}
            >
              Delete
            </button>
          </li>
        ))}
      </ul>
      {dialog?.type === 'new' && (
        <FormDialog
          title="New playlist"
          fields={[{ label: 'Playlist name' }]}
          submitLabel="Create"
          onClose={() => setDialog(null)}
          onSubmit={async ([name]) => {
            await playlistCreate(name);
            done('Playlist created.');
          }}
        />
      )}
      {dialog?.type === 'rename' && (
        <FormDialog
          title={`Rename ${dialog.playlist.name}`}
          fields={[{ label: 'New name' }]}
          submitLabel="Rename"
          onClose={() => setDialog(null)}
          onSubmit={async ([name]) => {
            await playlistRename(dialog.playlist.id, name);
            done('Playlist renamed.');
          }}
        />
      )}
      {dialog?.type === 'delete' && (
        <FormDialog
          title={`Delete ${dialog.playlist.name}?`}
          description="The media stay in the library."
          submitLabel="Delete"
          onClose={() => setDialog(null)}
          onSubmit={async () => {
            await playlistDelete(dialog.playlist.id);
            done('Playlist deleted.');
          }}
        />
      )}
      <Announcer {...notice} />
    </section>
  );
}

function Entries({
  playlist,
  onPlay,
  onClose,
}: {
  playlist: Playlist;
  onPlay: (item: ListItem) => void;
  onClose: () => void;
}) {
  const [entries, setEntries] = useState<PlaylistEntry[]>();
  const { notice, announce, fail } = useNotice();
  const refresh = useCallback(() => {
    playlistEntries(playlist.id).then(setEntries).catch(fail);
  }, [playlist.id, fail]);
  useEffect(refresh, [refresh]);

  // Reordering moves the focused row in the page, which drops the focus.
  const refocus = useRef('');
  useEffect(() => {
    if (!entries) return;
    const element = document.querySelector<HTMLElement>(
      `[data-nav-id="${refocus.current}"]`,
    );
    refocus.current = '';
    if (element) focusElement(element);
  }, [entries]);

  const move = (index: number, step: number, button: string) => {
    const entry = entries![index];
    const to = index + step;
    if (to < 0 || to >= entries!.length) {
      announce(`${itemName(entry)} is already ${step < 0 ? 'first' : 'last'}.`);
      return;
    }
    void playlistMoveEntry(playlist.id, entry.entryId, to)
      .then(() => {
        refocus.current = button;
        announce(
          `${itemName(entry)} moved to position ${to + 1} of ${entries!.length}.`,
        );
        refresh();
      })
      .catch(fail);
  };

  return (
    <section
      aria-label={`Playlist ${playlist.name}`}
      onKeyDownCapture={event => {
        const target = event.target as HTMLElement;
        if (BACK_KEYS.includes(event.key) && !target.closest('dialog')) {
          event.preventDefault();
          onClose();
        }
      }}
    >
      <h2>{playlist.name}</h2>
      <button data-nav-id="close-playlist" onClick={onClose} autoFocus>
        Back to playlists
      </button>
      <button
        data-nav-id="play-playlist"
        onClick={() =>
          void queuePlayPlaylist(playlist.id)
            .then(selection => announce(describe(selection)))
            .catch(fail)
        }
      >
        Play music and podcasts
      </button>
      {entries?.length === 0 && (
        <p>Empty. Add films, episodes, tracks and podcast episodes.</p>
      )}
      <ul className="media-list">
        {entries?.map((entry, index) => (
          <MediaRow
            key={entry.entryId}
            item={entry}
            navId={'entry-' + entry.entryId}
            onOpen={() => onPlay(entry)}
            onRefused={announce}
          >
            <button
              data-nav-id={'up-' + entry.entryId}
              aria-label={`Move ${itemName(entry)} up`}
              onClick={() => move(index, -1, 'up-' + entry.entryId)}
            >
              Move up
            </button>
            <button
              data-nav-id={'down-' + entry.entryId}
              aria-label={`Move ${itemName(entry)} down`}
              onClick={() => move(index, 1, 'down-' + entry.entryId)}
            >
              Move down
            </button>
            <button
              data-nav-id={'remove-' + entry.entryId}
              aria-label={`Remove ${itemName(entry)} from the playlist`}
              onClick={() =>
                void playlistRemoveEntry(playlist.id, entry.entryId)
                  .then(() => {
                    announce(`${itemName(entry)} removed.`);
                    refresh();
                  })
                  .catch(fail)
              }
            >
              Remove
            </button>
          </MediaRow>
        ))}
      </ul>
      <Announcer {...notice} />
    </section>
  );
}
