/** A requested permission in the words of the person accepting it. */
export function describePermission(permission: string): string {
  if (permission.startsWith('network:*.'))
    return `Contact any server of ${permission.slice(10)} (subdomains)`;
  if (permission.startsWith('network:'))
    return `Contact ${permission.slice(8)}`;
  const words: Record<string, string> = {
    'library.read': 'Read the titles of your library',
    'playback.control': 'Pause, resume and stop playback',
    'playback.events': 'Know what is being played',
    storage: 'Keep its own data on this computer',
    'ui.home-widget': 'Show a tile on the home screen',
  };
  return words[permission] ?? permission;
}
