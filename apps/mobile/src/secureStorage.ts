/**
 * The pairing credential of the TV (ADR-008): the device token and the
 * certificate fingerprint, encrypted with a key held by the Android Keystore.
 * Nothing else may persist them.
 */
import * as Keychain from 'react-native-keychain';
import { strings } from './strings';

const service = 'com.salokino.mobile.pairing';

export interface Pairing {
  deviceToken: string;
  /** SHA-256 fingerprint of the TV certificate, pinned for later requests. */
  certificateFingerprint: string;
  /** The TLS name of that certificate, which finds the TV again. */
  tlsName: string;
  /** How the TV was listed when pairing, shown to the user. */
  tvName: string;
}

/** A failure with a message that can be shown to the user. */
export class SecureStorageError extends Error {}

async function attempt<T>(message: string, work: () => Promise<T>): Promise<T> {
  try {
    return await work();
  } catch {
    // The native error is dropped: it may quote what was being stored.
    throw new SecureStorageError(message);
  }
}

/** Saves the pairing, replacing any earlier one. */
export function savePairing(pairing: Pairing): Promise<void> {
  return attempt(strings.pairingNotSaved, async () => {
    const saved = await Keychain.setGenericPassword(
      'pairing',
      JSON.stringify(pairing),
      {
        service,
        // AES key in the Keystore, usable without a biometric prompt.
        storage: Keychain.STORAGE_TYPE.AES_GCM_NO_AUTH,
        securityLevel: Keychain.SECURITY_LEVEL.SECURE_SOFTWARE,
      },
    );
    if (!saved) throw new Error();
  });
}

/** The saved pairing, or `null` when this phone is not paired. */
export function loadPairing(): Promise<Pairing | null> {
  return attempt(strings.pairingUnreadable, async () => {
    const found = await Keychain.getGenericPassword({ service });
    if (!found) return null;
    const { deviceToken, certificateFingerprint, tlsName, tvName } = JSON.parse(
      found.password,
    );
    if (
      [deviceToken, certificateFingerprint, tlsName, tvName].some(
        value => typeof value !== 'string' || value === '',
      )
    )
      throw new Error();
    return { deviceToken, certificateFingerprint, tlsName, tvName };
  });
}

/** Forgets the pairing; succeeds when there is none. */
export function deletePairing(): Promise<void> {
  return attempt(strings.pairingNotDeleted, async () => {
    await Keychain.resetGenericPassword({ service });
  });
}
