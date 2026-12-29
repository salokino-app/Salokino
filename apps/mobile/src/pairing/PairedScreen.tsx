import React, { useEffect, useState } from 'react';
import { ScrollView, Text } from 'react-native';
import type { Tv } from '../discovery/tv';
import { deletePairing, type Pairing } from '../secureStorage';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { styles } from '../ui/theme';
import { connect, type Connection } from './connect';

interface Props {
  pairing: Pairing;
  /** The pairing is gone: back to choosing a TV. */
  onForgotten: () => void;
  /** What to show once the TV is found. */
  children: (tv: Tv, lost: () => void) => React.ReactNode;
}

/** Reaches the paired TV, and offers a way out of every failure. */
export function PairedScreen(props: Props) {
  // Trying again starts from a fresh search.
  const [attempt, setAttempt] = useState(0);
  return (
    <Search key={attempt} {...props} onRetry={() => setAttempt(n => n + 1)} />
  );
}

function Search({
  pairing,
  onForgotten,
  onRetry,
  children,
}: Props & { onRetry: () => void }) {
  const [result, setResult] = useState<Connection | null>(null);
  const [error, setError] = useState('');

  useEffect(
    () =>
      connect(pairing, next => {
        // A revoked token is useless: drop it at once.
        if (next.status === 'revoked') void deletePairing().catch(() => {});
        setResult(next);
      }),
    [pairing],
  );

  const forget = () => {
    deletePairing()
      .then(onForgotten)
      .catch((reason: Error) => setError(reason.message));
  };

  if (result?.status === 'connected')
    return <>{children(result.tv, onRetry)}</>;

  const message = !result
    ? strings.connecting(pairing.tvName)
    : result.status === 'revoked'
      ? strings.revoked
      : result.status === 'certificate'
        ? strings.certificateChanged
        : strings.unreachable[result.reason];

  return (
    <ScrollView style={styles.screen} contentContainerStyle={styles.content}>
      <Text accessibilityRole="header" style={styles.heading}>
        {pairing.tvName}
      </Text>
      <Text accessibilityLiveRegion="polite" style={styles.text}>
        {message}
      </Text>
      {error !== '' && (
        <Text accessibilityRole="alert" style={styles.text}>
          {error}
        </Text>
      )}
      {result?.status === 'revoked' ? (
        <Button title={strings.pairAgain} onPress={onForgotten} />
      ) : (
        <>
          {result && <Button title={strings.tryAgain} onPress={onRetry} />}
          <Button title={strings.forgetTv} onPress={forget} secondary />
        </>
      )}
    </ScrollView>
  );
}
