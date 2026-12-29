import React from 'react';
import { act, fireEvent, render, screen } from '@testing-library/react-native';
import { onUploadProgress, tls } from '../src/pairing/tls';
import { MAX_SONG, ShareScreen } from '../src/share/ShareScreen';

jest.mock('../src/pairing/tls', () => ({
  tls: { pickAudio: jest.fn() },
  onUploadProgress: jest.fn(),
}));

const song = {
  uri: 'content://media/1',
  name: 'Tune.mp3',
  type: 'audio/mpeg',
  size: 1000,
};
const call = jest.fn();
const upload = jest.fn();
let progress: (percent: number) => void;

beforeEach(() => {
  jest.clearAllMocks();
  jest.mocked(tls.pickAudio).mockResolvedValue(song);
  jest.mocked(onUploadProgress).mockImplementation(listener => {
    progress = listener;
    return jest.fn();
  });
});

const show = () =>
  render(<ShareScreen call={call} upload={upload} connected />);
const press = (name: string) =>
  fireEvent.press(screen.getByRole('button', { name }));

test('sends a link, and shows why the TV refused one', async () => {
  await show();
  await fireEvent.changeText(
    screen.getByLabelText('Video link'),
    ' http://nas/film.mp4 ',
  );
  await press('Play link on TV');
  expect(call).toHaveBeenCalledWith('POST', '/share/link', {
    url: 'http://nas/film.mp4',
  });
  expect(screen.getByText('Playing on the TV.')).toBeOnTheScreen();
  call.mockRejectedValueOnce(new Error('Provide a direct video URL.'));
  await press('Play link on TV');
  expect(screen.getByText('Provide a direct video URL.')).toBeOnTheScreen();
});

test('uploads a picked song with its progress', async () => {
  const pending: (() => void)[] = [];
  upload.mockImplementation(
    () => new Promise<void>(resolve => pending.push(resolve)),
  );
  await show();
  await press('Choose a song to send');
  expect(upload).toHaveBeenCalledWith(song);
  await act(() => progress(40));
  expect(screen.getByText('40%')).toBeOnTheScreen();
  expect(
    screen.getByRole('button', { name: 'Choose a song to send' }),
  ).toBeDisabled();
  await act(() => pending[0]());
  expect(screen.queryByText('40%')).toBeNull();
  expect(screen.getByText('Playing on the TV.')).toBeOnTheScreen();
});

test('does not send a song that is too large, and reports a cut upload', async () => {
  jest
    .mocked(tls.pickAudio)
    .mockResolvedValueOnce({ ...song, size: MAX_SONG + 1 });
  await show();
  await press('Choose a song to send');
  expect(upload).not.toHaveBeenCalled();
  expect(screen.getByText(/larger than 100 MiB/)).toBeOnTheScreen();
  upload.mockRejectedValueOnce(new Error('The song could not be sent.'));
  await press('Choose a song to send');
  expect(screen.getByText('The song could not be sent.')).toBeOnTheScreen();
});
