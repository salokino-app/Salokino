import React, { useCallback, useEffect, useState } from 'react';
import { Text, TextInput, View } from 'react-native';
import type { Call } from '../remote/api';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { colors, styles } from '../ui/theme';
import { Choices } from './Choices';
import { layout } from './layout';
import { Row } from './Row';
import type { Page, Title, TitleRef } from './types';

interface Props {
  call: Call;
  profile: string | null;
  /** Changes when titles or sources did. */
  changes: number;
  onOpen: (title: TitleRef) => void;
}

export function LibraryScreen({ call, profile, changes, onOpen }: Props) {
  const [filter, setFilter] = useState<keyof typeof strings.filters>('all');
  const [text, setText] = useState('');
  const [query, setQuery] = useState('');
  const search =
    (filter === 'all' ? '' : `&media_kind=${filter}`) +
    (query ? `&q=${encodeURIComponent(query)}` : '');
  return (
    <View style={layout.column}>
      <Choices
        options={strings.filters}
        selected={filter}
        onSelect={setFilter}
      />
      <TextInput
        accessibilityLabel={strings.searchLibrary}
        placeholder={strings.searchLibrary}
        placeholderTextColor={colors.muted}
        returnKeyType="search"
        value={text}
        onChangeText={setText}
        onSubmitEditing={() => setQuery(text.trim())}
        style={[styles.card, styles.text]}
      />
      <Button title={strings.search} onPress={() => setQuery(text.trim())} />
      {/* A new search or library starts again from its first page. */}
      <Pages
        key={`${search} ${changes}`}
        call={call}
        profile={profile}
        search={search}
        onOpen={onOpen}
      />
    </View>
  );
}

function Pages({
  call,
  profile,
  search,
  onOpen,
}: Omit<Props, 'changes'> & { search: string }) {
  const [items, setItems] = useState<Title[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [error, setError] = useState('');

  const load = useCallback(
    (offset: number) => {
      call<Page>('GET', `/library/items?offset=${offset}${search}`).then(
        page => {
          if (page.active_profile_id !== profile) return;
          setError('');
          setItems(shown =>
            offset === 0 ? page.items : [...(shown ?? []), ...page.items],
          );
          setNext(page.next_offset ?? null);
        },
        (reason: Error) => setError(reason.message),
      );
    },
    [call, profile, search],
  );

  useEffect(() => load(0), [load]);

  return (
    <>
      {error !== '' && (
        <>
          <Text accessibilityRole="alert" style={styles.text}>
            {error}
          </Text>
          <Button title={strings.tryAgain} onPress={() => load(next ?? 0)} />
        </>
      )}
      {items === null && error === '' && (
        <Text accessibilityLiveRegion="polite" style={styles.muted}>
          {strings.loading}
        </Text>
      )}
      {items?.length === 0 && (
        <Text accessibilityLiveRegion="polite" style={styles.muted}>
          {strings.noTitles}
        </Text>
      )}
      {items?.map(item => (
        <Row
          key={`${item.media_kind}:${item.media_id}`}
          item={item}
          onPress={() => onOpen(item)}
        />
      ))}
      {next !== null && (
        <Button title={strings.more} onPress={() => load(next)} secondary />
      )}
    </>
  );
}
