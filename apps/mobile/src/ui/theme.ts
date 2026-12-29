import { StyleSheet } from 'react-native';

/** Android's smallest touch target. */
export const TOUCH = 48;

export const colors = {
  background: '#17212b',
  surface: '#24323f',
  text: '#ffffff',
  muted: '#c3ced8',
  accent: '#7cc4ff',
  onAccent: '#0b1620',
};

export const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: colors.background },
  content: { padding: 16, gap: 12 },
  heading: { color: colors.text, fontSize: 24, fontWeight: '600' },
  text: { color: colors.text, fontSize: 16 },
  muted: { color: colors.muted, fontSize: 14 },
  card: {
    minHeight: TOUCH,
    padding: 16,
    borderRadius: 8,
    backgroundColor: colors.surface,
    gap: 4,
  },
  button: {
    minHeight: TOUCH,
    minWidth: TOUCH,
    paddingHorizontal: 16,
    paddingVertical: 12,
    borderRadius: 8,
    backgroundColor: colors.accent,
    alignItems: 'center',
    justifyContent: 'center',
  },
  secondary: { backgroundColor: colors.surface },
  disabled: { opacity: 0.4 },
  buttonText: {
    color: colors.onAccent,
    fontSize: 16,
    fontWeight: '600',
    textAlign: 'center',
  },
  secondaryText: { color: colors.text },
});
