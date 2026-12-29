import { expect, it, vi } from 'vitest';
import { region } from './region';

it('falls back when the system locale is not a language tag', () => {
  const language = vi.spyOn(navigator, 'language', 'get');
  language.mockReturnValue('fr-FR');
  expect(region()).toBe('FR');
  language.mockReturnValue('c');
  expect(region()).toBe('US');
  language.mockRestore();
});
