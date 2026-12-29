import { downloadAdd } from '../api/downloads';
import type { MediaRef } from '../api/lists';

/** Queues a copy for offline playback and tells the outcome. */
export function DownloadButton({
  media,
  navId,
  label = 'Download',
  name,
  announce,
}: {
  media: MediaRef;
  navId: string;
  label?: string;
  /** What is saved, for the announcement. */
  name: string;
  announce: (message: string) => void;
}) {
  return (
    <button
      type="button"
      data-nav-id={navId}
      aria-label={`${label} ${name}`}
      onClick={() =>
        void downloadAdd(media).then(
          () => announce(`${name} is in your downloads.`),
          (reason: unknown) => announce(String(reason)),
        )
      }
    >
      {label}
    </button>
  );
}
