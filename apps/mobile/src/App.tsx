import React, { useEffect, useState } from 'react';
import { StatusBar, Text, View } from 'react-native';
import { DiscoveryScreen } from './discovery/DiscoveryScreen';
import type { Tv } from './discovery/tv';
import { PairedScreen } from './pairing/PairedScreen';
import { PairingScreen } from './pairing/PairingScreen';
import { deletePairing, loadPairing, type Pairing } from './secureStorage';
import { strings } from './strings';
import { Button } from './ui/Button';
import { styles } from './ui/theme';

export default function App() {
  // `undefined` while the saved pairing is read.
  const [pairing, setPairing] = useState<Pairing | null | undefined>();
  const [tv, setTv] = useState<Tv | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    loadPairing()
      .then(setPairing)
      .catch((reason: Error) => setError(reason.message));
  }, []);

  const forgotten = () => {
    setError('');
    setTv(null);
    setPairing(null);
  };

  let content;
  if (error)
    content = (
      <View style={styles.content}>
        <Text accessibilityRole="alert" style={styles.text}>
          {error}
        </Text>
        <Button
          title={strings.forgetTv}
          onPress={() =>
            void deletePairing()
              .then(forgotten)
              .catch((reason: Error) => setError(reason.message))
          }
        />
      </View>
    );
  else if (pairing === undefined) content = null;
  else if (pairing)
    content = (
      <PairedScreen pairing={pairing} onForgotten={forgotten}>
        {() => (
          <View style={styles.content}>
            <Text accessibilityRole="header" style={styles.heading}>
              {pairing.tvName}
            </Text>
            <Text style={styles.text}>{strings.connected}</Text>
            <Button
              title={strings.forgetTv}
              secondary
              onPress={() =>
                void deletePairing()
                  .then(forgotten)
                  .catch((reason: Error) => setError(reason.message))
              }
            />
          </View>
        )}
      </PairedScreen>
    );
  else if (tv)
    content = (
      <PairingScreen tv={tv} onBack={() => setTv(null)} onPaired={setPairing} />
    );
  else content = <DiscoveryScreen onSelect={setTv} />;

  return (
    // Android draws the app under the status bar.
    <View style={[styles.screen, { paddingTop: StatusBar.currentHeight }]}>
      {content}
    </View>
  );
}
