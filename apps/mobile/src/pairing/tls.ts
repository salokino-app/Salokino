/** The Kotlin module `SalokinoTls`: pinned HTTPS, probe and QR scanner. */
import { NativeEventEmitter, NativeModules } from 'react-native';

export interface Endpoint {
  address: string;
  port: number;
  /** The TLS name, verified against the certificate. */
  host: string;
}

export interface Response {
  status: number;
  body: string;
}

export interface SocketEvent {
  id: number;
  type: 'open' | 'message' | 'closed';
  text?: string;
  /** Close code, or the HTTP status of a refused upgrade, or 0. */
  code: number;
}

interface Native {
  probe(tv: Endpoint): Promise<string>;
  request(
    tv: Endpoint,
    pin: string,
    method: string,
    path: string,
    token: string | null,
    body: string | null,
  ): Promise<Response>;
  scanQr(prompt: string): Promise<string | null>;
}

/** `certificate`, `network`, `camera_denied` or `scan`. */
export const errorCode = (error: unknown) =>
  (error as { code?: string } | null)?.code ?? 'network';

function native(): Native {
  const module = NativeModules.SalokinoTls as Native | undefined;
  if (!module) throw Object.assign(new Error(), { code: 'network' });
  return module;
}

export const tls: Native = {
  probe: async tv => native().probe(tv),
  request: async (...request) => native().request(...request),
  scanQr: async prompt => native().scanQr(prompt),
};

let lastSocket = 0;

/** Opens the event socket, until the returned function is called. */
export function openEvents(
  tv: Endpoint,
  pin: string,
  token: string,
  listener: (event: SocketEvent) => void,
): () => void {
  const id = ++lastSocket;
  const module = NativeModules.SalokinoTls;
  if (!module) {
    listener({ id, type: 'closed', code: 0 });
    return () => {};
  }
  const subscription = new NativeEventEmitter(module).addListener(
    'salokinoSocket',
    event => {
      if ((event as SocketEvent).id === id) listener(event as SocketEvent);
    },
  );
  module.openEvents(id, tv, pin, token);
  return () => {
    subscription.remove();
    module.closeEvents(id);
  };
}
