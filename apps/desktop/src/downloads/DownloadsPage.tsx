import { Announcer } from '../Announcer';
import {
  downloadCancel,
  downloadList,
  downloadRemove,
  downloadRetry,
  formatBytes,
  type Download,
} from '../api/downloads';
import { queuePlayItems } from '../api/queue';
import { useNotice } from '../lists/useNotice';
import { NowPlaying } from '../music/NowPlaying';
import { focusElement } from '../nav/focus';
import { DownloadRow } from './DownloadRow';
import { useDownloads } from './useDownloads';
import '../music/music.css';

/** The downloads of the active profile. */
export function DownloadsPage({
  onPlay,
}: {
  /** Plays a film or an episode; music and podcasts play in the queue. */
  onPlay: (item: { path: string; title: string }) => void;
}) {
  const { notice, announce, fail } = useNotice();
  const { downloads, refresh } = useDownloads(downloadList, fail);

  const run = (action: Promise<unknown>, done: string) =>
    void action.then(() => {
      announce(done);
      refresh();
    }, fail);

  function play(job: Download) {
    if (job.mediaKind === 'film' || job.mediaKind === 'episode') {
      if (job.path) onPlay({ path: job.path, title: job.title });
    } else if (
      job.mediaKind === 'track' ||
      job.mediaKind === 'podcast_episode'
    ) {
      run(
        queuePlayItems(job.mediaKind, [job.mediaId], 0),
        `Playing ${job.title}.`,
      );
    }
  }

  // The row goes away: keep the focus on the page.
  function remove(job: Download) {
    const heading = document.querySelector<HTMLElement>('#downloads-back-to');
    if (heading) focusElement(heading);
    run(downloadRemove(job.id), `${job.title} removed.`);
  }

  return (
    <>
      <h1 id="downloads-back-to" tabIndex={-1}>
        Downloads
      </h1>
      <NowPlaying />
      {downloads && (
        <p>
          {formatBytes(downloads.usedBytes)} of{' '}
          {formatBytes(downloads.limitBytes)} used by all profiles.
        </p>
      )}
      {downloads?.jobs.length === 0 && (
        <p>
          Nothing saved. Use Download on a film, an episode or a track of a
          share, or on a podcast episode.
        </p>
      )}
      <ul className="track-list" aria-label="Downloads">
        {downloads?.jobs.map(job => (
          <li key={job.id} className="track-row">
            <DownloadRow job={job} />
            {job.status === 'complete' && job.path && (
              <button
                data-nav-id={'download-play-' + job.id}
                aria-label={`Play ${job.title}`}
                onClick={() => play(job)}
              >
                Play
              </button>
            )}
            {(job.status === 'queued' || job.status === 'downloading') && (
              <button
                data-nav-id={'download-action-' + job.id}
                aria-label={`Cancel ${job.title}`}
                onClick={() =>
                  run(downloadCancel(job.id), `${job.title} cancelled.`)
                }
              >
                Cancel
              </button>
            )}
            {(job.status === 'failed' || job.status === 'cancelled') && (
              <button
                data-nav-id={'download-action-' + job.id}
                aria-label={`Retry ${job.title}`}
                onClick={() =>
                  run(downloadRetry(job.id), `${job.title} queued again.`)
                }
              >
                Retry
              </button>
            )}
            <button
              data-nav-id={'download-remove-' + job.id}
              aria-label={`Remove ${job.title}`}
              onClick={() => remove(job)}
            >
              Remove
            </button>
          </li>
        ))}
      </ul>
      <Announcer {...notice} />
    </>
  );
}
