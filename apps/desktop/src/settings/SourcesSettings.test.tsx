import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { SourcesSettings, describeScan } from './SourcesSettings';
import * as library from '../api/library';
import * as watch from '../api/watch';
import type { ScanEvent, Source } from '../api/library';

let emitScan: (event: ScanEvent) => void = () => {};
let sources: Source[] = [];

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn(() => Promise.resolve('/media/Films')),
}));
vi.mock('../api/library', () => ({
  librarySources: vi.fn(() => Promise.resolve(sources)),
  libraryAddSource: vi.fn(() => Promise.resolve({})),
  libraryRescanSource: vi.fn(() => Promise.resolve()),
  libraryRemoveSource: vi.fn(() => Promise.resolve()),
  onLibraryScan: vi.fn((handler: (event: ScanEvent) => void) => {
    emitScan = handler;
    return Promise.resolve(() => {});
  }),
}));

vi.mock('../api/secrets', () => ({
  errorMessage: String,
  secretsStatus: vi.fn(() =>
    Promise.resolve({ keyringAvailable: true, vault: 'none' }),
  ),
}));

vi.mock('../api/profiles', () => ({
  profileList: vi.fn(() =>
    Promise.resolve({ profiles: [], activeId: null, lastActiveId: null }),
  ),
}));

vi.mock('../api/watch', () => ({
  watchState: vi.fn(() =>
    Promise.resolve({
      profileId: 1,
      autoplay: true,
      progress: [],
      continueWatching: [],
    }),
  ),
  setAutoplay: vi.fn(() => Promise.resolve()),
  onWatchChanged: vi.fn(() => Promise.resolve(() => {})),
}));

describe('SourcesSettings', () => {
  beforeEach(() => {
    sources = [
      {
        id: 1,
        name: 'Films',
        path: '/media/Films',
        mediaCount: 3,
        lastScannedAt: null,
        scanning: false,
        hasCredential: false,
      },
    ];
  });

  it('toggles the automatic next episode', async () => {
    render(<SourcesSettings onBack={() => {}} />);
    fireEvent.click(
      await screen.findByRole('button', {
        name: 'Play the next episode automatically · On',
      }),
    );
    expect(watch.setAutoplay).toHaveBeenCalledWith(false);
  });

  it('credits TMDB', () => {
    render(<SourcesSettings onBack={() => {}} />);
    expect(
      screen.getByText(
        'This product uses the TMDB API but is not endorsed or certified by TMDB.',
      ),
    ).toBeInTheDocument();
  });

  it('adds the chosen folder under the given name', async () => {
    render(<SourcesSettings onBack={() => {}} />);
    fireEvent.click(screen.getByRole('button', { name: 'Choose folder' }));
    await screen.findByText('/media/Films', { selector: 'span' });
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Movies' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add source' }));
    expect(library.libraryAddSource).toHaveBeenCalledWith(
      'Movies',
      '/media/Films',
    );
  });

  it('shows the scan progress and its result', async () => {
    render(<SourcesSettings onBack={() => {}} />);
    await screen.findByText(/3 files\)/);
    act(() =>
      emitScan({
        sourceId: 1,
        state: 'progress',
        scanned: 100,
        report: null,
        message: null,
      }),
    );
    const item = within(screen.getByRole('listitem'));
    expect(item.getByRole('status')).toBeEmptyDOMElement();
    expect(
      screen.getByText('Films: scanning, 100 files found'),
    ).toBeInTheDocument();
    act(() =>
      emitScan({
        sourceId: 1,
        state: 'done',
        scanned: 4,
        report: { added: 1, modified: 0, removed: 0, skipped: 0, total: 4 },
        message: null,
      }),
    );
    expect(item.getByRole('status')).toHaveTextContent(
      'Films: 4 files, 1 added, 0 modified, 0 removed',
    );
  });

  it('shows a scan already running when the screen is opened', async () => {
    sources = [{ ...sources[0], scanning: true }];
    render(<SourcesSettings onBack={() => {}} />);
    await screen.findByLabelText('Scanning Films');
    expect(screen.getByRole('button', { name: 'Rescan Films' })).toBeDisabled();
  });

  it('reports a partial scan', () => {
    const event: ScanEvent = {
      sourceId: 1,
      state: 'done',
      scanned: 3,
      report: { added: 0, modified: 0, removed: 0, skipped: 2, total: 3 },
      message: null,
    };
    expect(describeScan(event, 'Films')).toContain('Partial scan: 2 folders');
  });

  it('removes a source from the library', async () => {
    render(<SourcesSettings onBack={() => {}} />);
    fireEvent.click(
      await screen.findByRole('button', {
        name: 'Remove Films from the library',
      }),
    );
    expect(library.libraryRemoveSource).toHaveBeenCalledWith(1);
  });

  it('describes a failed scan', () => {
    const event: ScanEvent = {
      sourceId: 1,
      state: 'error',
      scanned: 0,
      report: null,
      message: 'folder not found',
    };
    expect(describeScan(event, 'Films')).toBe(
      'Films: scan failed, folder not found',
    );
  });
});
