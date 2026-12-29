import React, { useState } from 'react';
import { Text } from 'react-native';
import { strings } from '../strings';
import { Button } from './Button';
import { styles } from './theme';

/** The app's name, and what it is for. */
export function About() {
  const [shown, setShown] = useState(false);
  return (
    <>
      <Text style={styles.muted}>{strings.title}</Text>
      <Button
        testID="about-toggle"
        title={shown ? strings.hideAbout : strings.showAbout}
        expanded={shown}
        onPress={() => setShown(!shown)}
        secondary
      />
      {shown && (
        <Text
          testID="about-text"
          accessibilityLiveRegion="polite"
          style={styles.text}
        >
          {strings.about}
        </Text>
      )}
    </>
  );
}
