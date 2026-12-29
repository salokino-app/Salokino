import React, { useState } from 'react';
import { Text, View } from 'react-native';
import type { Call } from '../remote/api';
import { time } from '../remote/state';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { styles } from '../ui/theme';
import { layout } from './layout';
import type { Detail, TitleRef } from './types';
import { useLoad } from './useLoad';

export function TitleDetail({
  call,
  title,
  changes,
  onClose,
}: {
  call: Call;
  title: TitleRef;
  changes: number;
  onClose: () => void;
}) {
  const path = `${title.media_kind}/${title.media_id}`;
  // Read again after an action of this screen changed a list.
  const [edits, setEdits] = useState(0);
  const [outcome, setOutcome] = useState('');
  const { data, error } = useLoad<Detail>(
    call,
    `/library/items/${path}`,
    `${changes} ${edits}`,
  );
  const act = (work: Promise<unknown>, done: string) => {
    setOutcome('');
    work.then(
      () => {
        setOutcome(done);
        setEdits(n => n + 1);
      },
      (reason: Error) => setOutcome(reason.message),
    );
  };
  const selection = {
    media_kind: title.media_kind,
    media_id: title.media_id,
  };
  const progress = data?.saved_progress;
  const shelf = (
    name: string,
    listed: boolean,
    add: string,
    remove: string,
  ) => (
    <Button
      title={listed ? remove : add}
      onPress={() =>
        act(call(listed ? 'DELETE' : 'PUT', `/${name}/${path}`), '')
      }
      secondary
    />
  );

  return (
    <View style={layout.column}>
      <Button title={strings.close} onPress={onClose} secondary />
      {error !== undefined && (
        <Text accessibilityRole="alert" style={styles.text}>
          {error}
        </Text>
      )}
      {!data && error === undefined && (
        <Text style={styles.muted}>{strings.loading}</Text>
      )}
      {data && !error && (
        <>
          <Text accessibilityRole="header" style={styles.heading}>
            {data.title}
          </Text>
          <Text style={styles.muted}>
            {[data.subtitle, data.year, !data.available && strings.unavailable]
              .filter(Boolean)
              .join(' · ')}
          </Text>
          {data.summary !== null && (
            <Text style={styles.text}>{data.summary}</Text>
          )}
          {progress && (
            <Text style={styles.muted}>
              {progress.status === 'finished'
                ? strings.watched
                : strings.resume(time(progress.position_ms))}
            </Text>
          )}
          <Button
            title={strings.playOnTv}
            disabled={!data.available}
            onPress={() =>
              act(call('POST', '/playback/start', selection), strings.started)
            }
          />
          <Button
            title={strings.addToQueue}
            disabled={!data.available}
            onPress={() =>
              act(call('POST', '/queue/entries', selection), strings.queued)
            }
          />
          {shelf(
            'favourites',
            data.favourite,
            strings.addFavourite,
            strings.removeFavourite,
          )}
          {title.media_kind === 'film' &&
            shelf(
              'watchlist',
              data.watchlisted,
              strings.addWatchlist,
              strings.removeWatchlist,
            )}
        </>
      )}
      <Text accessibilityLiveRegion="polite" style={styles.text}>
        {outcome}
      </Text>
    </View>
  );
}
