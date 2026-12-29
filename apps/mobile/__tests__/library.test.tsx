import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react-native';
import { Vibration } from 'react-native';
import { openEvents, tls, type SocketEvent } from '../src/pairing/tls';
import { RETRY_MS } from '../src/remote/live';
import { RemoteScreen } from '../src/remote/RemoteScreen';
import type { TvState } from '../src/remote/state';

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
  playback: { state: 'idle', volume: 50 },
  progress: { position_ms: 0, duration_ms: null },
  media: null,
  tracks: {
    status: 'idle',
    audio_tracks: [],
    subtitle_tracks: [],
    audio_track_id: null,
    subtitle_track_id: null,
  },
  entries: [],
  sources: [],
};

const film = (media_id: string, title: string) => ({
  media_kind: 'film',
  media_id,
  title,
  subtitle: '',
  available: true,
});

let socket: (event: Omit<SocketEvent, 'id'>) => void;
let current = snapshot;
/** What each `METHOD path` answers; a status of 400 or more is a refusal. */
let answers: Record<string, { status?: number; body?: unknown }>;

beforeEach(() => {
  jest.clearAllMocks();
  jest.useFakeTimers();
  jest.spyOn(Vibration, 'vibrate').mockImplementation(() => {});
  current = snapshot;
  answers = {
    'GET /library/items?offset=0': {
      body: {
        active_profile_id: '1',
        items: [film('1', 'Alpha')],
        next_offset: 1,
      },
    },
    'GET /library/items?offset=1': {
      body: {
        active_profile_id: '1',
        items: [film('2', 'Bravo')],
        next_offset: null,
      },
    },
    'GET /library/items/film/1': {
      body: {
        ...film('1', 'Alpha'),
        year: 1999,
        summary: 'A story.',
        saved_progress: { status: 'in_progress', position_ms: 65_000 },
        favourite: false,
        watchlisted: true,
      },
    },
  };
  jest.mocked(openEvents).mockImplementation((_tv, _pin, _token, listener) => {
    socket = event => listener({ id: 1, ...event });
    return jest.fn();
  });
  jest
    .mocked(tls.request)
    .mockImplementation(async (_tv, _pin, method, path) => {
      const route = path.replace('/api/v1', '');
      if (route === '/state')
        return { status: 200, body: JSON.stringify(current) };
      const answer = answers[`${method} ${route}`] ?? {};
      return {
        status: answer.status ?? 200,
        body: JSON.stringify(answer.body ?? {}),
      };
    });
});
afterEach(() => jest.useRealTimers());

const emit = (event: Omit<SocketEvent, 'id'>) => act(() => socket(event));
const message = (event: string, revision: number, data: unknown) =>
  emit({
    type: 'message',
    code: 0,
    text: JSON.stringify({ event, revision, data }),
  });
const press = (name: string | RegExp) =>
  fireEvent.press(screen.getByRole('button', { name }));
const tab = (name: string) =>
  fireEvent.press(screen.getByRole('radio', { name }));
const requests = () =>
  jest
    .mocked(tls.request)
    .mock.calls.map(
      ([, , method, path]) => `${method} ${path.replace('/api/v1', '')}`,
    );

async function open() {
  await render(
    <RemoteScreen
      tv={tv}
      pairing={pairing}
      onLost={jest.fn()}
      onForget={jest.fn()}
    />,
  );
  await emit({ type: 'open', code: 0 });
}

test('browses page by page and starts a title on the TV', async () => {
  await open();
  await tab('Library');
  await press('Show more');
  expect(screen.getByRole('button', { name: 'Alpha' })).toBeOnTheScreen();
  expect(screen.getByRole('button', { name: 'Bravo' })).toBeOnTheScreen();
  expect(screen.queryByRole('button', { name: 'Show more' })).toBeNull();

  await press('Alpha');
  expect(screen.getByText('A story.')).toBeOnTheScreen();
  expect(screen.getByText('Resumes from 1:05')).toBeOnTheScreen();
  await press('Play on TV');
  expect(screen.getByText('Playing on the TV.')).toBeOnTheScreen();
  await press('Add to queue');
  await press('Add to favourites');
  await press('Remove from watchlist');
  expect(requests()).toEqual(
    expect.arrayContaining([
      'POST /playback/start',
      'POST /queue/entries',
      'PUT /favourites/film/1',
      'DELETE /watchlist/film/1',
    ]),
  );
  await press('Back to the list');
  expect(screen.getByRole('button', { name: 'Bravo' })).toBeOnTheScreen();
});

test('searches, and says when nothing matches or a selection is stale', async () => {
  answers['GET /library/items?offset=0&q=zzz%20y'] = {
    body: { active_profile_id: '1', items: [], next_offset: null },
  };
  answers['POST /queue/entries'] = {
    status: 503,
    body: { error: { message: 'The source cannot be reached.' } },
  };
  await open();
  await tab('Library');
  await press('Alpha');
  await press('Add to queue');
  expect(screen.getByText('The source cannot be reached.')).toBeOnTheScreen();
  await press('Back to the list');

  await fireEvent.changeText(
    screen.getByLabelText('Search the library'),
    'zzz y',
  );
  await press('Search');
  expect(screen.getByText('Nothing to show.')).toBeOnTheScreen();
});

test('drops the titles of another profile', async () => {
  await open();
  await tab('Library');
  await press('Alpha');
  // Profile 2 sees one other film.
  current = { ...snapshot, revision: 30, active_profile_id: '2' };
  answers['GET /library/items?offset=0'] = {
    body: { active_profile_id: '2', items: [film('3', 'Kids film')] },
  };
  await message('profile.changed', 29, { active_profile_id: '2' });
  expect(screen.queryByText('Alpha')).toBeNull();
  expect(screen.queryByText('A story.')).toBeNull();
  expect(screen.getByRole('button', { name: 'Kids film' })).toBeOnTheScreen();

  // An answer still built for the earlier profile is ignored.
  answers['GET /library/items?offset=0'] = {
    body: { active_profile_id: '1', items: [film('1', 'Alpha')] },
  };
  await message('library.changed', 31, {});
  expect(screen.queryByText('Alpha')).toBeNull();
});

test('clears while reconnecting and reads the library again', async () => {
  await open();
  await tab('Library');
  await emit({ type: 'closed', code: 1013 });
  expect(screen.queryByRole('button', { name: 'Alpha' })).toBeNull();
  answers['GET /library/items?offset=0'] = {
    body: { active_profile_id: '1', items: [film('4', 'New film')] },
  };
  await act(() => jest.advanceTimersByTime(RETRY_MS[0]));
  await emit({ type: 'open', code: 0 });
  expect(screen.getByRole('button', { name: 'New film' })).toBeOnTheScreen();
});

const entry = (id: string, title: string) => ({
  entry_id: id,
  media_kind: 'film' as const,
  media_id: id,
  title,
});

test('edits the queue and follows changes made on the TV', async () => {
  current = {
    ...snapshot,
    entries: [entry('e1', 'Alpha'), entry('e2', 'Bravo')],
  };
  answers['GET /queue'] = { body: { entries: current.entries } };
  await open();
  await tab('Queue');
  expect(screen.getByRole('button', { name: 'Move Alpha up' })).toBeDisabled();
  await press('Move Bravo up');
  await press('Remove Alpha');
  expect(requests()).toEqual(
    expect.arrayContaining([
      'PUT /queue/entries/e2/position',
      'DELETE /queue/entries/e1',
    ]),
  );

  answers['GET /queue'] = { body: { entries: [] } };
  await message('queue.changed', 11, { entries: [] });
  expect(screen.getByText('The queue is empty.')).toBeOnTheScreen();
});

test('shows the lists of the profile', async () => {
  answers['GET /favourites'] = {
    body: { active_profile_id: '1', items: [film('1', 'Alpha')] },
  };
  answers['GET /playlists'] = {
    body: {
      active_profile_id: '1',
      playlists: [{ playlist_id: '5', name: 'Mix' }],
    },
  };
  answers['GET /playlists/5'] = {
    body: { active_profile_id: '1', items: [film('2', 'Bravo')] },
  };
  await open();
  await tab('My list');
  expect(screen.getByRole('button', { name: 'Alpha' })).toBeOnTheScreen();
  await tab('Playlists');
  await press('Mix');
  expect(screen.getByRole('button', { name: 'Bravo' })).toBeOnTheScreen();
});
