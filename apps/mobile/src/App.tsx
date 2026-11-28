import React from 'react';
import { StyleSheet, Text, View } from 'react-native';
import { strings } from './strings';

export default function App() {
  return (
    <View style={styles.screen}>
      <Text accessibilityRole="header" style={styles.heading}>
        {strings.title}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#17212b',
  },
  heading: {
    color: '#ffffff',
    fontSize: 28,
    fontWeight: '600',
  },
});
