import { fireEvent, render, screen } from '@testing-library/react';
import { mockIPC } from '@tauri-apps/api/mocks';
import { expect, test } from 'vitest';
import { DownloadsPage } from './DownloadsPage';

const job = {
  mediaKind: 'film',
  mediaId: 1,
  totalBytes: 2 * 1024 ** 2,
  doneBytes: 0,
  error: null,
  profile: 'Sam',
};

test('offers what each state allows and plays a complete copy', async () => {
  const calls: [string, unknown][] = [];
  const played: string[] = [];
  mockIPC(
    (command, args) => {
      calls.push([command, args]);
      if (command === 'download_list')
        return {
          jobs: [
            {
              ...job,
              id: 1,
              title: 'Saved',
              path: 'smb://nas/media/a.mkv',
              status: 'complete',
            },
            {
              ...job,
              id: 2,
              title: 'Broken',
              path: 'smb://nas/media/b.mkv',
              status: 'failed',
              error: 'The disk is full.',
            },
          ],
          usedBytes: 2 * 1024 ** 2,
          limitBytes: 1024 ** 3,
          folder: null,
        };
      return null;
    },
    { shouldMockEvents: true },
  );
  render(<DownloadsPage onPlay={({ path }) => played.push(path)} />);

  expect(await screen.findByText('Available offline')).toBeTruthy();
  expect(screen.getByText('The disk is full.')).toBeTruthy();
  expect(screen.getByText(/2 MB of 1.0 GB used/)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Play Saved' }));
  expect(played).toEqual(['smb://nas/media/a.mkv']);
  fireEvent.click(screen.getByRole('button', { name: 'Retry Broken' }));
  expect(calls).toContainEqual(['download_retry', { id: 2 }]);
  expect(screen.queryByRole('button', { name: 'Cancel Broken' })).toBeNull();
});
