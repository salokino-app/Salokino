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
  pairWith: (tv: string) => `Pair with ${tv}`,
  openOnTv:
    'On the TV, open Settings, Phone remote, then Pair a phone. Then scan its QR code.',
  scanQr: 'Scan the QR code',
  typeCode: 'Type the code instead',
  scanPrompt: 'Point the camera at the QR code on the TV.',
  notOurQr: 'This is not the pairing code of a Salokino TV.',
  cameraDenied:
    'The camera is not allowed. Allow it in the Android settings, or type the code instead.',
  scanFailed: 'The scanner could not be opened. Type the code instead.',
  compareFingerprint:
    'Compare every group with the fingerprint shown on the TV. Continue only if they are identical.',
  fingerprintMatches: 'They are identical',
  fingerprintDiffers: 'They differ',
  fingerprintMismatch:
    'Pairing stopped: something else is answering for this TV. Check the network and the TV you chose.',
  enterCode: 'Type the six digits shown on the TV.',
  codeLabel: 'Pairing code',
  pairButton: 'Pair',
  working: 'Contacting the TV…',
  pairingProblems: {
    wrong: 'Wrong code. Check the TV screen and try again.',
    closed:
      'The pairing window of the TV is closed or expired. Open a new one on the TV.',
    limited: 'Too many tries. Wait a minute, then try again.',
    certificate:
      'The TV presented another certificate than expected. Nothing was sent. Check the TV you chose and start again.',
    network:
      'The TV could not be reached. Check that both are on the same network, then try again.',
    refused: 'The TV refused the request. Open a new pairing window and retry.',
  },
  connecting: (tv: string) => `Looking for ${tv}…`,
  connected: 'Connected.',
  revoked:
    'The TV removed this phone. Open a new pairing window on the TV to pair again.',
  certificateChanged:
    'The certificate of the TV changed, so nothing was sent to it. If you replaced it on the TV, forget this TV and pair again.',
  unreachable: {
    not_found:
      'The TV was not found. Check that it is on, and on the same network as this phone.',
    permission:
      'Android does not let the app search the local network. Allow it in the settings.',
    network: 'This phone is not on Wi-Fi. Connect it to the network of the TV.',
    failed: 'The search could not start.',
  },
  reconnecting: 'Reconnecting…',
  nothingPlaying: 'Nothing is playing',
  playbackState: { idle: 'Stopped', playing: 'Playing', paused: 'Paused' },
  progress: 'Playback position',
  positionOf: (position: string, duration: string) =>
    `${position} of ${duration}`,
  back10: 'Back 10 seconds',
  forward10: 'Forward 10 seconds',
  play: 'Play',
  pause: 'Pause',
  volumeDown: 'Volume down',
  volumeUp: 'Volume up',
  volume: (volume: number | undefined) =>
    volume === undefined ? 'Volume' : `Volume ${volume}%`,
  keys: {
    up: 'Up',
    down: 'Down',
    left: 'Left',
    right: 'Right',
    enter: 'OK',
    back: 'Back',
  },
  audio: 'Audio',
  subtitles: 'Subtitles',
  off: 'Off',
  commandFailed: 'The TV did not get the command.',
  tryAgain: 'Try again',
  forgetTv: 'Forget this TV',
  pairAgain: 'Pair again',
  pairingNotSaved:
    'The pairing could not be saved securely. Restart the phone, then pair again.',
  pairingUnreadable:
    'The saved pairing cannot be read. Remove it, then pair the TV again.',
  pairingNotDeleted:
    'The pairing could not be removed. Try again, or clear the app storage in Android settings.',
};
