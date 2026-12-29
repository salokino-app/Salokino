import { useEffect, useState } from 'react';
import {
  playlistAdd,
  playlistCreate,
  playlistsList,
  type MediaRef,
  type Playlist,
} from '../api/lists';
import { FormDialog } from '../settings/FormDialog';

/** Adds to a chosen playlist, or to a new one. */
export function AddToPlaylist({
  media,
  title,
  onAdded,
  onFail,
  onClose,
}: {
  media: MediaRef;
  title: string;
  onAdded: (message: string) => void;
  onFail: (reason: unknown) => void;
  onClose: () => void;
}) {
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [chosen, setChosen] = useState<number>();
  useEffect(() => {
    playlistsList().then(setPlaylists).catch(onFail);
  }, [onFail]);

  return (
    <FormDialog
      title={`Add ${title} to a playlist`}
      fields={[{ label: 'Or a new playlist name' }]}
      submitLabel="Add"
      onClose={onClose}
      onSubmit={async ([name]) => {
        const id = name.trim() ? await playlistCreate(name) : chosen;
        if (id === undefined) throw { message: 'Choose a playlist.' };
        await playlistAdd(id, media);
        const added = name.trim() || playlists.find(p => p.id === id)?.name;
        onAdded(`${title} added to ${added}.`);
      }}
    >
      <div role="group" aria-label="Playlists">
        {playlists.map(playlist => (
          <button
            key={playlist.id}
            type="button"
            aria-pressed={playlist.id === chosen}
            onClick={() => setChosen(playlist.id)}
          >
            {playlist.id === chosen ? '✓ ' : ''}
            {playlist.name}
          </button>
        ))}
      </div>
    </FormDialog>
  );
}
