import React, { useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text } from 'react-native';
import { strings } from './strings';

export default function App() {
  const [aboutShown, setAboutShown] = useState(false);

  // Text follows the system size; the screen scrolls rather than clips.
  return (
    <ScrollView style={styles.screen} contentContainerStyle={styles.content}>
      <Text accessibilityRole="header" style={styles.heading}>
        {strings.title}
      </Text>
      <Pressable
        testID="about-toggle"
        accessibilityRole="button"
        accessibilityState={{ expanded: aboutShown }}
        onPress={() => setAboutShown(!aboutShown)}
        style={styles.button}
      >
        <Text style={styles.text}>
          {aboutShown ? strings.hideAbout : strings.showAbout}
        </Text>
      </Pressable>
      {aboutShown && (
        <Text
          testID="about-text"
          accessibilityLiveRegion="polite"
          style={styles.text}
        >
          {strings.about}
        </Text>
      )}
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
    gap: 24,
    padding: 24,
  },
  heading: {
    color: '#ffffff',
    fontSize: 28,
    fontWeight: '600',
  },
  button: {
    minHeight: 48,
    justifyContent: 'center',
    paddingHorizontal: 24,
    borderWidth: 2,
    borderColor: '#ffffff',
    borderRadius: 8,
  },
  text: {
    color: '#ffffff',
    fontSize: 18,
    textAlign: 'center',
  },
});
