import { StyleSheet } from 'react-native';

/** Rows wrap, so that large text never pushes a control off the screen. */
export const layout = StyleSheet.create({
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  column: { gap: 8 },
});
