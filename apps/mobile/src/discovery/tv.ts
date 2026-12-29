/** A TV found on the network, checked against the discovery contract. */
export interface Tv {
  /** The advertised name, for example `Salokino (living)`. */
  name: string;
  address: string;
  port: number;
  /** The TLS name of its certificate (the `host` TXT attribute). */
  host: string;
}

/** A resolved service as the native module reports it. */
export interface Service {
  name: string;
  address: string;
  port: number;
  attributes: Record<string, string>;
}

const API_VERSION = '1';
const LABEL = '[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?';
/** An ASCII hostname without a trailing dot. */
const HOSTNAME = new RegExp(`^${LABEL}(\\.${LABEL})*$`);

/** Keeps the services of a supported version with a valid TLS name. */
export function tvsFrom(services: Service[]): Tv[] {
  return services.flatMap(({ name, address, port, attributes }) => {
    const { api, host } = attributes;
    return api === API_VERSION &&
      host !== undefined &&
      host.length <= 253 &&
      HOSTNAME.test(host) &&
      address !== '' &&
      port > 0 &&
      port <= 65535
      ? [{ name, address, port, host }]
      : [];
  });
}
