import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react-native';
import App from '../src/App';
import { EMPTY_AFTER_MS } from '../src/discovery/DiscoveryScreen';
import { discover, type Update } from '../src/discovery/nsd';
import { tvsFrom, type Service } from '../src/discovery/tv';

jest.mock('../src/discovery/nsd', () => ({ discover: jest.fn() }));

const service = (name: string, address = '192.0.2.1'): Service => ({
  name,
  address,
  port: 8443,
  attributes: { api: '1', host: 'salokino-42ca71de.local' },
});

let send: (update: Update) => void;
const stop = jest.fn();

beforeEach(() => {
  jest.clearAllMocks();
  jest.useFakeTimers();
  jest.mocked(discover).mockImplementation(listener => {
    send = listener;
    return stop;
  });
});
afterEach(() => jest.useRealTimers());

test('accepts only supported services with a valid TLS name', () => {
  const bad = (attributes: Record<string, string>) => ({
    ...service('bad'),
    attributes,
  });
  const tvs = tvsFrom([
    service('b'),
    bad({ host: 'a.local' }),
    bad({ api: '2', host: 'a.local' }),
    bad({ api: '1' }),
    bad({ api: '1', host: 'a.local.' }),
    bad({ api: '1', host: 'evil.local/path' }),
    { ...service('no address'), address: '' },
    service('a'),
  ]);
  expect(tvs.map(tv => tv.name)).toEqual(['b', 'a']);
});

test('lists TVs, follows their disappearance and selects one', async () => {
  await render(<App />);
  expect(
    screen.getByText('Searching for TVs on this network…'),
  ).toBeOnTheScreen();
  await act(() =>
    send({ services: [service('Kitchen'), service('Living', '192.0.2.2')] }),
  );
  expect(screen.getByText('2 TVs found')).toBeOnTheScreen();
  await act(() => send({ services: [service('Living', '192.0.2.2')] }));
  expect(screen.queryByText('Kitchen')).toBeNull();
  await fireEvent.press(
    screen.getByRole('button', { name: 'Living, 192.0.2.2' }),
  );
  expect(screen.getByText('Pair with Living')).toBeOnTheScreen();
  expect(stop).toHaveBeenCalled();
});

test('says when nothing is found, without stopping the search', async () => {
  await render(<App />);
  await act(() => jest.advanceTimersByTime(EMPTY_AFTER_MS));
  expect(screen.getByText(/No TV found yet/)).toBeOnTheScreen();
  await act(() => send({ services: [service('Late')] }));
  expect(screen.getByText('Late')).toBeOnTheScreen();
});

test.each([
  ['permission', /Allow it in the settings/, 'Open settings'],
  ['network', /not on Wi-Fi/, 'Search again'],
  ['failed', /could not start/, 'Search again'],
] as const)('explains a %s failure', async (failure, message, action) => {
  await render(<App />);
  await act(() => send({ services: [service('Gone')] }));
  await act(() => send({ failure }));
  expect(screen.getByText(message)).toBeOnTheScreen();
  expect(screen.queryByText('Gone')).toBeNull();
  expect(screen.getByRole('button', { name: action })).toBeOnTheScreen();
  await fireEvent.press(screen.getByRole('button', { name: 'Search again' }));
  expect(discover).toHaveBeenCalledTimes(2);
});
