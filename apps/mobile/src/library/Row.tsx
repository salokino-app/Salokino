import React from 'react';
import { Pressable, Text } from 'react-native';
import { strings } from '../strings';
import { styles } from '../ui/theme';
import type { Title } from './types';

/** One title; TalkBack reads it as a single button. */
export function Row({ item, onPress }: { item: Title; onPress?: () => void }) {
  const details = [item.subtitle, !item.available && strings.unavailable]
    .filter(Boolean)
    .join(' · ');
  return (
    <Pressable
      accessibilityRole={onPress ? 'button' : 'text'}
      accessibilityLabel={details ? `${item.title}, ${details}` : item.title}
      onPress={onPress}
      style={styles.card}
    >
      <Text style={styles.text}>{item.title}</Text>
      {details !== '' && <Text style={styles.muted}>{details}</Text>}
    </Pressable>
  );
}
