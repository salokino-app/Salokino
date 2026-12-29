import React from 'react';
import { Pressable, Text, View } from 'react-native';
import { styles } from '../ui/theme';
import { layout } from './layout';

/** A row of exclusive choices, the selected one marked by more than colour. */
export function Choices<T extends string>({
  options,
  selected,
  onSelect,
}: {
  options: Record<T, string>;
  selected: T;
  onSelect: (value: T) => void;
}) {
  return (
    <View accessibilityRole="radiogroup" style={layout.row}>
      {(Object.keys(options) as T[]).map(value => (
        <Pressable
          key={value}
          accessibilityRole="radio"
          accessibilityLabel={options[value]}
          accessibilityState={{ checked: value === selected }}
          onPress={() => onSelect(value)}
          style={[styles.button, styles.secondary]}
        >
          <Text style={[styles.buttonText, styles.secondaryText]}>
            {value === selected ? `✓ ${options[value]}` : options[value]}
          </Text>
        </Pressable>
      ))}
    </View>
  );
}
