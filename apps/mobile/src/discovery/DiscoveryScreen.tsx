import React, { useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Linking,
  Pressable,
  ScrollView,
  Text,
} from 'react-native';
import { strings } from '../strings';
import { About } from '../ui/About';
import { Button } from '../ui/Button';
import { colors, styles } from '../ui/theme';
import { discover, type Failure } from './nsd';
import { tvsFrom, type Tv } from './tv';

/** After this long without any TV, say so instead of only spinning. */
export const EMPTY_AFTER_MS = 10_000;

interface Props {
  onSelect: (tv: Tv) => void;
}

/** The TVs on the network. Choosing one leads to pairing. */
export function DiscoveryScreen({ onSelect }: Props) {
  // Searching again starts from a fresh screen.
  const [search, setSearch] = useState(0);
  return (
    <Search
      key={search}
      onSelect={onSelect}
      onRetry={() => setSearch(n => n + 1)}
    />
  );
}

function Search({ onSelect, onRetry }: Props & { onRetry: () => void }) {
  const [tvs, setTvs] = useState<Tv[]>([]);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [waited, setWaited] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setWaited(true), EMPTY_AFTER_MS);
    const stop = discover(update => {
      if ('failure' in update) {
        setFailure(update.failure);
        setTvs([]);
      } else {
        setFailure(null);
        setTvs(tvsFrom(update.services));
      }
    });
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, []);

  const status = failure
    ? strings.discoveryFailures[failure]
    : tvs.length > 0
      ? strings.found(tvs.length)
      : waited
        ? strings.noTv
        : strings.searching;

  return (
    <ScrollView style={styles.screen} contentContainerStyle={styles.content}>
      <About />
      <Text accessibilityRole="header" style={styles.heading}>
        {strings.chooseTv}
      </Text>
      <Text accessibilityLiveRegion="polite" style={styles.text}>
        {status}
      </Text>
      {!failure && tvs.length === 0 && !waited && (
        <ActivityIndicator
          accessibilityLabel={strings.searching}
          color={colors.accent}
          size="large"
        />
      )}
      {tvs.map(tv => (
        <Pressable
          key={tv.name}
          accessibilityRole="button"
          accessibilityLabel={`${tv.name}, ${tv.address}`}
          onPress={() => onSelect(tv)}
          style={styles.card}
        >
          <Text style={styles.text}>{tv.name}</Text>
          <Text style={styles.muted}>{tv.address}</Text>
        </Pressable>
      ))}
      {failure === 'permission' && (
        <Button
          title={strings.openSettings}
          onPress={() => void Linking.openSettings()}
        />
      )}
      {(failure || waited) && (
        <Button title={strings.searchAgain} onPress={onRetry} secondary />
      )}
    </ScrollView>
  );
}
