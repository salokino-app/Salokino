import React, { useState } from 'react';
import { Text, View } from 'react-native';
import type { Call } from '../remote/api';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { styles } from '../ui/theme';
import { Choices } from './Choices';
import { layout } from './layout';
import { Row } from './Row';
import { isPlayable, type Page, type TitleRef } from './types';
import { useLoad } from './useLoad';

interface Playlists {
  active_profile_id: string;
  playlists: { playlist_id: string; name: string }[];
}

interface Props {
  call: Call;
  profile: string | null;
  changes: number;
  onOpen: (title: TitleRef) => void;
}

function Titles({
  call,
  profile,
  changes,
  path,
  onOpen,
}: Props & { path: string }) {
  const { data, error } = useLoad<Page>(call, path, String(changes));
  if (error !== undefined)
    return (
      <Text accessibilityRole="alert" style={styles.text}>
        {error}
      </Text>
    );
  if (!data || data.active_profile_id !== profile)
    return <Text style={styles.muted}>{strings.loading}</Text>;
  if (data.items.length === 0)
    return <Text style={styles.muted}>{strings.noTitles}</Text>;
  return (
    <>
      {data.items.map((item, index) => (
        <Row
          // A playlist may hold a title twice.
          key={`${index}:${item.media_kind}:${item.media_id}`}
          item={item}
          onPress={isPlayable(item.media_kind) ? () => onOpen(item) : undefined}
        />
      ))}
    </>
  );
}

export function ListsScreen(props: Props) {
  const { call, profile, changes } = props;
  const [shelf, setShelf] =
    useState<keyof typeof strings.shelves>('favourites');
  const [playlist, setPlaylist] = useState<string | null>(null);
  const playlists = useLoad<Playlists>(call, '/playlists', String(changes));
  const owned =
    playlists.data?.active_profile_id === profile
      ? playlists.data.playlists
      : [];
  return (
    <View style={layout.column}>
      <Choices
        options={strings.shelves}
        selected={shelf}
        onSelect={value => {
          setShelf(value);
          setPlaylist(null);
        }}
      />
      {shelf !== 'playlists' ? (
        <Titles key={shelf} {...props} path={`/${shelf}`} />
      ) : playlist !== null ? (
        <>
          <Button
            title={strings.close}
            onPress={() => setPlaylist(null)}
            secondary
          />
          <Titles {...props} path={`/playlists/${playlist}`} />
        </>
      ) : (
        <>
          {owned.length === 0 && (
            <Text style={styles.muted}>{strings.noTitles}</Text>
          )}
          {owned.map(found => (
            <Button
              key={found.playlist_id}
              title={found.name}
              onPress={() => setPlaylist(found.playlist_id)}
              secondary
            />
          ))}
        </>
      )}
    </View>
  );
}
