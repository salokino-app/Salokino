import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SourceAlerts } from './SourceAlerts';
import * as health from '../api/health';

vi.mock('../api/health', async original => ({
  ...(await original<typeof health>()),
  libraryRetrySource: vi.fn(() => Promise.resolve('online')),
}));

describe('SourceAlerts', () => {
  it('says what is wrong with each source and retries it', async () => {
    render(
      <SourceAlerts
        sources={[
          { id: 1, name: 'NAS', state: 'refused' },
          { id: 2, name: 'Disk', state: 'online' },
          { id: 3, name: 'Attic', state: 'share-not-found' },
        ]}
      />,
    );
    expect(screen.getByText(/NAS refused the login/)).toBeInTheDocument();
    expect(screen.getByText(/Attic no longer has/)).toBeInTheDocument();
    expect(screen.queryByText(/Disk/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Retry NAS' }));
    expect(health.libraryRetrySource).toHaveBeenCalledWith(1);
    await screen.findByText('NAS is back online.');
  });
});
