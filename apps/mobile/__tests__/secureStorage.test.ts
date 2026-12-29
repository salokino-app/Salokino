import * as Keychain from 'react-native-keychain';
import {
  deletePairing,
  loadPairing,
  savePairing,
  SecureStorageError,
} from '../src/secureStorage';

const pairing = {
  deviceToken: 'token-1',
  certificateFingerprint: 'ab'.repeat(32),
  tlsName: 'salokino-ab.local',
  tvName: 'Living room',
};

beforeEach(async () => {
  await deletePairing();
  jest.clearAllMocks();
});

test('saves, replaces and deletes the pairing in the Keystore', async () => {
  expect(await loadPairing()).toBeNull();
  await savePairing(pairing);
  await savePairing({ ...pairing, deviceToken: 'token-2' });
  expect((await loadPairing())?.deviceToken).toBe('token-2');
  expect(Keychain.setGenericPassword).toHaveBeenLastCalledWith(
    'pairing',
    expect.any(String),
    expect.objectContaining({
      storage: Keychain.STORAGE_TYPE.AES_GCM_NO_AUTH,
    }),
  );
  await deletePairing();
  await deletePairing();
  expect(await loadPairing()).toBeNull();
});

test('reports an unavailable store without repeating the secret', async () => {
  jest
    .mocked(Keychain.setGenericPassword)
    .mockRejectedValueOnce(new Error('token-1'));
  const failure = await savePairing(pairing).catch((error: unknown) => error);
  expect(failure).toBeInstanceOf(SecureStorageError);
  expect((failure as Error).message).not.toContain('token-1');

  jest.mocked(Keychain.setGenericPassword).mockResolvedValueOnce(false);
  await expect(savePairing(pairing)).rejects.toBeInstanceOf(SecureStorageError);
  jest.mocked(Keychain.getGenericPassword).mockRejectedValueOnce(new Error());
  await expect(loadPairing()).rejects.toBeInstanceOf(SecureStorageError);
  jest.mocked(Keychain.resetGenericPassword).mockRejectedValueOnce(new Error());
  await expect(deletePairing()).rejects.toBeInstanceOf(SecureStorageError);
});

test('refuses a damaged entry', async () => {
  jest
    .mocked(Keychain.getGenericPassword)
    .mockResolvedValueOnce({ password: '{}' } as never);
  await expect(loadPairing()).rejects.toBeInstanceOf(SecureStorageError);
});
