import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react-native';
import App from '../src/App';
import { discover, type Update } from '../src/discovery/nsd';
import { SEARCH_MS } from '../src/pairing/connect';
import { parseQr } from '../src/pairing/pair';
import { tls } from '../src/pairing/tls';
import { deletePairing, loadPairing, savePairing } from '../src/secureStorage';

jest.mock('../src/discovery/nsd', () => ({ discover: jest.fn() }));
jest.mock('../src/pairing/tls', () => ({
  ...jest.requireActual('../src/pairing/tls'),
  tls: { probe: jest.fn(), request: jest.fn(), scanQr: jest.fn() },
  openEvents: jest.fn(() => () => {}),
}));

const fingerprint = 'ab'.repeat(32);
const secret = 'aqscJy7hDb5hmsIy9LNv4A';
const qr = JSON.stringify({
  fingerprint_sha256: fingerprint,
  qr_secret: secret,
});
const services: Update = {
  services: [
    {
      name: 'Living',
      address: '192.0.2.1',
      port: 8443,
      attributes: { api: '1', host: 'salokino-ab.local' },
    },
  ],
};
const stored = {
  deviceToken: 'token',
  certificateFingerprint: fingerprint,
  tlsName: 'salokino-ab.local',
  tvName: 'Living',
};
const reply = (status: number, body: unknown = {}) => ({
  status,
  body: JSON.stringify(body),
});
const failure = (code: string) => Object.assign(new Error(), { code });
const press = (name: string) =>
  fireEvent.press(screen.getByRole('button', { name }));

beforeEach(async () => {
  jest.clearAllMocks();
  jest.useFakeTimers();
  jest.mocked(discover).mockImplementation(listener => {
    listener(services);
    return () => {};
  });
  await deletePairing();
});
afterEach(() => jest.useRealTimers());

async function chooseTv() {
  await render(<App />);
  await press('Living, 192.0.2.1');
}

test('reads only the QR code of a TV', () => {
  expect(parseQr(qr)).toEqual({ fingerprint, qrSecret: secret });
  for (const other of [
    'https://example.com',
    '{}',
    JSON.stringify({ fingerprint_sha256: 'ab', qr_secret: secret }),
    JSON.stringify({ fingerprint_sha256: fingerprint, qr_secret: 'x' }),
  ])
    expect(parseQr(other)).toBeNull();
});

test('pairs from the QR code, pinned to its fingerprint, and saves it', async () => {
  jest.mocked(tls.scanQr).mockResolvedValue(qr);
  jest
    .mocked(tls.request)
    .mockResolvedValueOnce(reply(201, { device_token: 'token' }))
    .mockResolvedValue(reply(200));
  await chooseTv();
  await press('Scan the QR code');
  const [tv, pin, method, path, token, body] = jest.mocked(tls.request).mock
    .calls[0];
  expect([tv.host, pin, method, path, token]).toEqual([
    'salokino-ab.local',
    fingerprint,
    'POST',
    '/api/v1/pair',
    null,
  ]);
  expect(JSON.parse(body!)).toEqual(
    expect.objectContaining({ platform: 'android', qr_secret: secret }),
  );
  expect(await loadPairing()).toEqual(stored);
  expect(screen.getByRole('button', { name: 'Up' })).toBeOnTheScreen();
});

test('types the code after comparing the fingerprint, and recovers', async () => {
  jest.mocked(tls.probe).mockResolvedValue(fingerprint);
  await chooseTv();
  await press('Type the code instead');
  expect(screen.getByText(/^ABAB ABAB/)).toBeOnTheScreen();
  await press('They differ');
  expect(screen.getByText(/something else is answering/)).toBeOnTheScreen();
  expect(tls.request).not.toHaveBeenCalled();

  await press('Type the code instead');
  await press('They are identical');
  const enter = async (code: string) => {
    await fireEvent.changeText(screen.getByLabelText('Pairing code'), code);
    await press('Pair');
  };
  for (const [response, message] of [
    [reply(403), /Wrong code/],
    [reply(409), /closed or expired/],
    [reply(429), /Too many tries/],
  ] as const) {
    jest.mocked(tls.request).mockResolvedValueOnce(response);
    await enter('041782');
    expect(screen.getByText(message)).toBeOnTheScreen();
  }
  jest.mocked(tls.request).mockRejectedValueOnce(failure('network'));
  await enter('041782');
  expect(screen.getByText(/could not be reached/)).toBeOnTheScreen();
  // A changed certificate sends the user back to the start.
  jest.mocked(tls.request).mockRejectedValueOnce(failure('certificate'));
  await enter('041782');
  expect(screen.getByText(/another certificate/)).toBeOnTheScreen();
  expect(screen.queryByLabelText('Pairing code')).toBeNull();
  expect(await loadPairing()).toBeNull();
});

test('refuses a foreign QR code and a denied camera', async () => {
  jest.mocked(tls.scanQr).mockResolvedValueOnce('hello');
  await chooseTv();
  await press('Scan the QR code');
  expect(screen.getByText(/not the pairing code/)).toBeOnTheScreen();
  jest.mocked(tls.scanQr).mockRejectedValueOnce(failure('camera_denied'));
  await press('Scan the QR code');
  expect(screen.getByText(/camera is not allowed/)).toBeOnTheScreen();
  expect(tls.request).not.toHaveBeenCalled();
});

test('forgets the token of a revoked phone', async () => {
  await savePairing(stored);
  jest.mocked(tls.request).mockResolvedValue(reply(401));
  await render(<App />);
  expect(screen.getByText(/removed this phone/)).toBeOnTheScreen();
  expect(await loadPairing()).toBeNull();
  await press('Pair again');
  expect(screen.getByText('Choose a TV')).toBeOnTheScreen();
});

test('keeps the token from a TV whose certificate changed', async () => {
  await savePairing(stored);
  jest.mocked(tls.request).mockRejectedValue(failure('certificate'));
  await render(<App />);
  await act(() => jest.advanceTimersByTime(SEARCH_MS));
  expect(screen.getByText(/certificate of the TV changed/)).toBeOnTheScreen();
  expect(await loadPairing()).toEqual(stored);
  await press('Forget this TV');
  expect(await loadPairing()).toBeNull();
});

test('offers to retry when the TV is not on the network', async () => {
  await savePairing(stored);
  jest.mocked(discover).mockImplementation(() => () => {});
  await render(<App />);
  expect(screen.getByText('Looking for Living…')).toBeOnTheScreen();
  await act(() => jest.advanceTimersByTime(SEARCH_MS));
  expect(screen.getByText(/TV was not found/)).toBeOnTheScreen();
  expect(tls.request).not.toHaveBeenCalled();
  jest.mocked(discover).mockImplementation(listener => {
    listener({ failure: 'network' });
    return () => {};
  });
  await press('Try again');
  expect(screen.getByText(/not on Wi-Fi/)).toBeOnTheScreen();
});
