import React, { useState } from 'react';
import { Pressable, Text, View } from 'react-native';
import type { Call } from '../remote/api';
import type { QueueEntry } from '../remote/state';
import { strings } from '../strings';
import { styles } from '../ui/theme';
import { layout } from './layout';
import { useLoad } from './useLoad';

type Named = QueueEntry & { title: string };

function Action({
  label,
  text,
  disabled,
  onPress,
}: {
  label: string;
  text: string;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ disabled: !!disabled }}
      disabled={disabled}
      onPress={onPress}
      style={[styles.button, styles.secondary, disabled && styles.disabled]}
    >
      <Text style={[styles.buttonText, styles.secondaryText]}>{text}</Text>
    </Pressable>
  );
}

export function QueueScreen({
  call,
  entries,
  changes,
}: {
  call: Call;
  /** As the events give it: the titles are read when it changes. */
  entries: QueueEntry[];
  changes: number;
}) {
  const [outcome, setOutcome] = useState('');
  const { data, error } = useLoad<{ entries: Named[] }>(
    call,
    '/queue',
    `${entries.map(entry => entry.entry_id).join()} ${changes}`,
  );
  const act = (method: string, path: string, body?: object) => {
    setOutcome('');
    call(method, path, body).catch((reason: Error) =>
      setOutcome(reason.message),
    );
  };
  const move = (entry: Named, position: number) =>
    act('PUT', `/queue/entries/${entry.entry_id}/position`, { position });
  const shown = data?.entries ?? [];

  return (
    <View style={layout.column}>
      {(error ?? outcome) !== '' && (
        <Text accessibilityRole="alert" style={styles.text}>
          {error ?? outcome}
        </Text>
      )}
      {!data && error === undefined && (
        <Text style={styles.muted}>{strings.loading}</Text>
      )}
      {data && shown.length === 0 && (
        <Text style={styles.muted}>{strings.emptyQueue}</Text>
      )}
      {shown.map((entry, index) => (
        <View key={entry.entry_id} style={styles.card}>
          <Text style={styles.text}>{entry.title}</Text>
          <View style={layout.row}>
            <Action
              label={strings.moveUp(entry.title)}
              text={strings.up}
              disabled={index === 0}
              onPress={() => move(entry, index - 1)}
            />
            <Action
              label={strings.moveDown(entry.title)}
              text={strings.down}
              disabled={index === shown.length - 1}
              onPress={() => move(entry, index + 1)}
            />
            <Action
              label={strings.remove(entry.title)}
              text={strings.removeShort}
              onPress={() => act('DELETE', `/queue/entries/${entry.entry_id}`)}
            />
          </View>
        </View>
      ))}
    </View>
  );
}
