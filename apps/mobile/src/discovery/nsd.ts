/** The Android NsdManager module (`SalokinoDiscovery`, Kotlin). */
import { NativeEventEmitter, NativeModules, Platform } from 'react-native';
import type { Service } from './tv';

export type Failure = 'permission' | 'network' | 'failed';
export type Update = { services: Service[] } | { failure: Failure };

/** Browses until the returned function is called. */
export function discover(listener: (update: Update) => void): () => void {
  const native = NativeModules.SalokinoDiscovery;
  if (Platform.OS !== 'android' || !native) {
    listener({ failure: 'failed' });
    return () => {};
  }
  const subscription = new NativeEventEmitter(native).addListener(
    'salokinoDiscovery',
    update => listener(update as Update),
  );
  native.start();
  return () => {
    subscription.remove();
    native.stop();
  };
}
