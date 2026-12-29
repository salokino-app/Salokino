import React, { useState } from 'react';
import { StatusBar, Text, View } from 'react-native';
import { DiscoveryScreen } from './discovery/DiscoveryScreen';
import type { Tv } from './discovery/tv';
import { strings } from './strings';
import { Button } from './ui/Button';
import { styles } from './ui/theme';

export default function App() {
  const [tv, setTv] = useState<Tv | null>(null);
  return (
    // Android draws the app under the status bar.
    <View style={[styles.screen, { paddingTop: StatusBar.currentHeight }]}>
      {tv ? (
        <View style={styles.content}>
          <Text accessibilityRole="header" style={styles.heading}>
            {tv.name}
          </Text>
          <Text style={styles.text}>
            {tv.address}:{tv.port}
          </Text>
          <Text style={styles.text}>{strings.pairingUnavailable}</Text>
          <Button title={strings.back} onPress={() => setTv(null)} />
        </View>
      ) : (
        <DiscoveryScreen onSelect={setTv} />
      )}
    </View>
  );
}
