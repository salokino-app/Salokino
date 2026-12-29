/**
 * The country the metadata provider is asked about. A system set to the C or
 * POSIX locale reports a language the browser refuses.
 */
export function region(): string {
  try {
    return new Intl.Locale(navigator.language).region ?? 'US';
  } catch {
    return 'US';
  }
}
