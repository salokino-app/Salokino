/** The pairing exchange of docs/architecture/api-pairing.md. */
import { errorCode, tls, type Endpoint } from './tls';

export type Proof = { code: string } | { qr_secret: string };

export type Problem =
  | 'wrong'
  | 'closed'
  | 'limited'
  | 'certificate'
  | 'network'
  | 'refused';

export class PairingError extends Error {
  problem: Problem;
  constructor(problem: Problem) {
    super(problem);
    this.problem = problem;
  }
}

const FINGERPRINT = /^[0-9a-f]{64}$/;

/** The two strings of the TV's QR code, or `null` for any other code. */
export function parseQr(
  text: string,
): { fingerprint: string; qrSecret: string } | null {
  try {
    const { fingerprint_sha256: fingerprint, qr_secret: qrSecret } =
      JSON.parse(text);
    return typeof fingerprint === 'string' &&
      FINGERPRINT.test(fingerprint) &&
      typeof qrSecret === 'string' &&
      /^[A-Za-z0-9_-]{22}$/.test(qrSecret)
      ? { fingerprint, qrSecret }
      : null;
  } catch {
    return null;
  }
}

/** The fingerprint in groups of four, as the TV shows it. */
export const grouped = (fingerprint: string) =>
  (fingerprint.toUpperCase().match(/.{1,4}/g) ?? []).join(' ');

const PROBLEMS: Record<number, Problem> = {
  403: 'wrong',
  409: 'closed',
  429: 'limited',
};

/** Exchanges one proof for a device token over the pinned connection. */
export async function pair(
  tv: Endpoint,
  pin: string,
  name: string,
  proof: Proof,
): Promise<string> {
  let response;
  try {
    response = await tls.request(
      tv,
      pin,
      'POST',
      '/api/v1/pair',
      null,
      JSON.stringify({ name, platform: 'android', ...proof }),
    );
  } catch (error) {
    throw new PairingError(
      errorCode(error) === 'certificate' ? 'certificate' : 'network',
    );
  }
  if (response.status === 201) {
    const token = JSON.parse(response.body).device_token;
    if (typeof token === 'string' && token !== '') return token;
  }
  throw new PairingError(PROBLEMS[response.status] ?? 'refused');
}
