/** A request to the paired TV; rejects with the message to show. */
export type Call = <T = unknown>(
  method: string,
  path: string,
  body?: object,
) => Promise<T>;
