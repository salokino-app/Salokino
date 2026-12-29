import React from 'react';
import { ScrollView, StyleSheet, Text } from 'react-native';
import { strings } from './strings';

export default function App() {
  // Text follows the system size; the screen scrolls rather than clips.
  return (
    <ScrollView style={styles.screen} contentContainerStyle={styles.content}>
      <Text accessibilityRole="header" style={styles.heading}>
        {strings.title}
      </Text>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  screen: {
    backgroundColor: '#17212b',
  },
  content: {
    flexGrow: 1,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 16,
  },
  heading: {
    color: '#ffffff',
    fontSize: 28,
    fontWeight: '600',
  },
});
