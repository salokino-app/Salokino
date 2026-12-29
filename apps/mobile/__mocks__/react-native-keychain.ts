/** In-memory stand-in for the Android Keystore, applied to every test. */
const entries = new Map<string, { username: string; password: string }>();

export const STORAGE_TYPE = { AES_GCM_NO_AUTH: 'KeystoreAESGCM_NoAuth' };
export const SECURITY_LEVEL = { SECURE_SOFTWARE: 'SECURE_SOFTWARE' };

export const setGenericPassword = jest.fn(
  async (username: string, password: string, options: { service: string }) => {
    entries.set(options.service, { username, password });
    return { service: options.service };
  },
);
export const getGenericPassword = jest.fn(
  async (options: { service: string }) => entries.get(options.service) ?? false,
);
export const resetGenericPassword = jest.fn(
  async (options: { service: string }) => {
    entries.delete(options.service);
    return true;
  },
);
