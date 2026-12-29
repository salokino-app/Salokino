import { formatBytes, type Download } from '../api/downloads';

const STATUS = {
  queued: 'Waiting',
  downloading: 'Downloading',
  complete: 'Available offline',
  failed: 'Failed',
  cancelled: 'Cancelled',
};

/** What a job is and how far it got, in words as well as a bar. */
export function DownloadRow({ job }: { job: Download }) {
  const { doneBytes, totalBytes } = job;
  return (
    <>
      <strong>{job.title}</strong>
      <span>{STATUS[job.status]}</span>
      {job.status === 'downloading' && (
        <>
          <progress
            aria-label={`Progress of ${job.title}`}
            value={totalBytes ? doneBytes : undefined}
            max={totalBytes ?? undefined}
          />
          <span>
            {formatBytes(doneBytes)}
            {totalBytes ? ` of ${formatBytes(totalBytes)}` : ''}
          </span>
        </>
      )}
      {job.status === 'complete' && totalBytes !== null && (
        <span>{formatBytes(totalBytes)}</span>
      )}
      {job.error && <span>{job.error}</span>}
    </>
  );
}
