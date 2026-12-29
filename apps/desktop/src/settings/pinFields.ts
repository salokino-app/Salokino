import type { Field } from './FormDialog';

export const NEW_PIN: Field[] = [
  { label: 'New PIN (4 digits)', kind: 'pin' },
  { label: 'Repeat the PIN', kind: 'pin' },
];

/** The PIN typed twice, or a message for the form. */
export function sameTwice(pin: string, repeat: string): string {
  if (pin !== repeat) throw { message: 'The two PINs differ.' };
  return pin;
}
