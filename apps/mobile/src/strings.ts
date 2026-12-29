export const strings = {
  title: 'Salokino Remote',
  back: 'Back',
  chooseTv: 'Choose a TV',
  searching: 'Searching for TVs on this network…',
  noTv: 'No TV found yet. Check that it is on, and that this phone uses the same Wi-Fi network.',
  found: (count: number) => (count === 1 ? '1 TV found' : `${count} TVs found`),
  discoveryFailures: {
    permission:
      'Android does not let the app search the local network. Allow it in the settings.',
    network: 'This phone is not on Wi-Fi. Connect it to the network of the TV.',
    failed: 'The search could not start.',
  },
  openSettings: 'Open settings',
  searchAgain: 'Search again',
  pairingUnavailable: 'Pairing is not available in this version yet.',
  pairingNotSaved:
    'The pairing could not be saved securely. Restart the phone, then pair again.',
  pairingUnreadable:
    'The saved pairing cannot be read. Remove it, then pair the TV again.',
  pairingNotDeleted:
    'The pairing could not be removed. Try again, or clear the app storage in Android settings.',
};
