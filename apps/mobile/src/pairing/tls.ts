/** The Kotlin module `SalokinoTls`: pinned HTTPS, probe and QR scanner. */
import { NativeModules } from 'react-native';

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
