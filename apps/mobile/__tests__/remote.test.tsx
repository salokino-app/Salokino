import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react-native';
import { AppState, Vibration, type AppStateStatus } from 'react-native';
import { openEvents, tls, type SocketEvent } from '../src/pairing/tls';
import { RETRY_MS } from '../src/remote/live';
import { REPEAT_MS, RemoteScreen } from '../src/remote/RemoteScreen';
import { apply, time, type TvState } from '../src/remote/state';

jest.mock('../src/pairing/tls', () => ({
  tls: { request: jest.fn() },
  openEvents: jest.fn(),
}));

const tv = { address: '192.0.2.1', port: 8443, host: 'salokino-ab.local' };
const pairing = {
  deviceToken: 'token',
  certificateFingerprint: 'ab'.repeat(32),
  tlsName: tv.host,
  tvName: 'Living',
};
const snapshot: TvState = {
  revision: 10,
  active_profile_id: '1',
  playback: { state: 'playing', volume: 50 },
  progress: { position_ms: 65_000, duration_ms: 70_000 },
  media: { title: 'Big Buck Bunny' },
  tracks: {
    status: 'ready',
    audio_tracks: [
      { id: 'aud_1', label: 'English' },
      { id: 'aud_2', label: 'French' },
    ],
    subtitle_tracks: [{ id: 'sub_1', label: 'German' }],
    audio_track_id: 'aud_1',
    subtitle_track_id: null,
  },
  entries: [],
  sources: [],
};

let socket: (event: Omit<SocketEvent, 'id'>) => void;
let current = snapshot;
const onLost = jest.fn();
const onForget = jest.fn();

beforeEach(() => {
  jest.clearAllMocks();
  jest.useFakeTimers();
  jest.spyOn(Vibration, 'vibrate').mockImplementation(() => {});
  current = snapshot;
  jest.mocked(openEvents).mockImplementation((_tv, _pin, _token, listener) => {
    socket = event => listener({ id: 1, ...event });
    return jest.fn();
  });
  jest.mocked(tls.request).mockImplementation(async (_tv, _pin, _m, path) => ({
    status: 200,
    body: path === '/api/v1/state' ? JSON.stringify(current) : '{}',
  }));
});
afterEach(() => jest.useRealTimers());

const emit = (event: Omit<SocketEvent, 'id'>) => act(() => socket(event));
const message = (event: string, revision: number, data: unknown) =>
  emit({
    type: 'message',
    code: 0,
    text: JSON.stringify({ event, revision, data }),
  });
const press = (name: string) =>
  fireEvent.press(screen.getByRole('button', { name }));
const commands = () =>
  jest
    .mocked(tls.request)
    .mock.calls.filter(call => call[3] !== '/api/v1/state')
    .map(([, , method, path, , body]) => [
      method,
      path.replace('/api/v1', ''),
      body && JSON.parse(body),
    ]);

async function open() {
  await render(
    <RemoteScreen
      tv={tv}
      pairing={pairing}
      onLost={onLost}
      onForget={onForget}
    />,
  );
  await emit({ type: 'open', code: 0 });
}

test('applies only newer revisions and formats times', () => {
  const stale = { event: 'media.changed', revision: 10, data: { media: null } };
  expect(apply(snapshot, stale)).toBe(snapshot);
  expect(apply(snapshot, { ...stale, revision: 11 }).media).toBeNull();
  expect([time(5000), time(65_000), time(3_723_000)]).toEqual([
    '0:05',
    '1:05',
    '1:02:03',
  ]);
});

test('shows the state and follows newer events', async () => {
  await open();
  expect(screen.getByText('Big Buck Bunny')).toBeOnTheScreen();
  expect(screen.getByText('1:05 / 1:10')).toBeOnTheScreen();
  await message('playback.state', 9, { state: 'paused', volume: 1 });
  expect(screen.getByText('Playing')).toBeOnTheScreen();
  await message('playback.state', 12, { state: 'paused', volume: 40 });
  expect(screen.getByText('Paused')).toBeOnTheScreen();
  expect(screen.getByText('Volume 40%')).toBeOnTheScreen();
  await message('media.changed', 13, { media: null });
  expect(screen.getByText('Nothing is playing')).toBeOnTheScreen();
});

test('sends every control to the API with a haptic tick', async () => {
  await open();
  await press('Pause');
  await press('Back 10 seconds');
  await press('Forward 10 seconds');
  await press('Volume up');
  await press('OK');
  await press('Back');
  await press('Up');
  await fireEvent.press(screen.getByRole('radio', { name: 'Audio: French' }));
  await fireEvent.press(
    screen.getByRole('radio', { name: 'Subtitles: German' }),
  );
  await fireEvent.press(screen.getByRole('radio', { name: 'Subtitles: Off' }));
  expect(commands()).toEqual([
    ['POST', '/playback/pause', null],
    ['PUT', '/playback/position', { position_ms: 55_000 }],
    // Never past the end.
    ['PUT', '/playback/position', { position_ms: 70_000 }],
    ['PUT', '/volume', { volume: 55 }],
    ['POST', '/navigation', { key: 'enter' }],
    ['POST', '/navigation', { key: 'back' }],
    ['POST', '/navigation', { key: 'up' }],
    ['PUT', '/playback/audio-track', { track_id: 'aud_2' }],
    ['PUT', '/playback/subtitle-track', { track_id: 'sub_1' }],
    ['PUT', '/playback/subtitle-track', { track_id: null }],
  ]);
  expect(Vibration.vibrate).toHaveBeenCalledTimes(10);
  expect(screen.getByRole('radio', { name: 'Audio: English' })).toBeChecked();
});

test('repeats a held arrow until it is released', async () => {
  await open();
  const down = screen.getByRole('button', { name: 'Down' });
  await fireEvent(down, 'longPress');
  await act(() => jest.advanceTimersByTime(REPEAT_MS * 2));
  await fireEvent(down, 'pressOut');
  await act(() => jest.advanceTimersByTime(REPEAT_MS * 5));
  expect(commands()).toHaveLength(3);
});

test('shows why the TV refused a command', async () => {
  await open();
  jest.mocked(tls.request).mockResolvedValueOnce({
    status: 403,
    body: JSON.stringify({ error: { message: 'Finish on the TV first.' } }),
  });
  await press('OK');
  expect(screen.getByText('Finish on the TV first.')).toBeOnTheScreen();
  jest.mocked(tls.request).mockRejectedValueOnce(new Error());
  await press('OK');
  expect(screen.getByText(/did not get the command/)).toBeOnTheScreen();
});

test('reconnects with a fresh snapshot, then gives up', async () => {
  await open();
  await emit({ type: 'closed', code: 1013 });
  expect(screen.getByText('Reconnecting…')).toBeOnTheScreen();
  expect(screen.getByRole('button', { name: 'OK' })).toBeDisabled();
  await act(() => jest.advanceTimersByTime(RETRY_MS[0]));
  current = { ...snapshot, revision: 50, media: { title: 'Another' } };
  await emit({ type: 'open', code: 0 });
  expect(screen.getByText('Another')).toBeOnTheScreen();

  for (const wait of RETRY_MS) {
    await emit({ type: 'closed', code: 0 });
    await act(() => jest.advanceTimersByTime(wait));
  }
  expect(onLost).not.toHaveBeenCalled();
  await emit({ type: 'closed', code: 0 });
  expect(onLost).toHaveBeenCalledTimes(1);
});

test('reads the state again when the profile changes', async () => {
  await open();
  current = { ...snapshot, revision: 20, media: null };
  await message('profile.changed', 19, { active_profile_id: '2' });
  expect(screen.getByText('Nothing is playing')).toBeOnTheScreen();
});

test.each([1008, 401])('gives the pairing up on %s', async code => {
  await open();
  await emit({ type: 'closed', code });
  expect(onLost).toHaveBeenCalled();
});

test('opens a fresh socket when the app comes back', async () => {
  const listen = jest.spyOn(AppState, 'addEventListener');
  await open();
  const change = listen.mock.calls[0][1] as (state: AppStateStatus) => void;
  await act(() => change('active'));
  expect(openEvents).toHaveBeenCalledTimes(1);
  await act(() => change('background'));
  await act(() => change('active'));
  expect(openEvents).toHaveBeenCalledTimes(2);
});

test('forgets the TV on request', async () => {
  await open();
  await press('Forget this TV');
  expect(onForget).toHaveBeenCalled();
});
