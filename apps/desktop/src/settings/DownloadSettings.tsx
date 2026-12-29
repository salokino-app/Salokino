import { useState } from 'react';
import { Announcer } from '../Announcer';
import {
  downloadAdminList,
  downloadRemove,
  downloadSetSettings,
  formatBytes,
} from '../api/downloads';
import { DownloadRow } from '../downloads/DownloadRow';
import { useDownloads } from '../downloads/useDownloads';
import { TextField } from '../input/TextField';
import { useNotice } from '../lists/useNotice';

const GB = 1024 ** 3;

/** The download folder, the storage limit and every account's copies. */
export function DownloadSettings() {
  const { notice, announce, fail } = useNotice();
  const { downloads, refresh } = useDownloads(downloadAdminList, fail);
  const [folder, setFolder] = useState<string>();
  const [limit, setLimit] = useState<string>();
  if (!downloads) return <Announcer {...notice} />;
  const limitText = limit ?? String(Math.round(downloads.limitBytes / GB));

  function save() {
    const gigabytes = Number(limitText);
    if (!Number.isFinite(gigabytes) || gigabytes <= 0) {
      announce('Enter the storage limit as a number of gigabytes.');
      return;
    }
    downloadSetSettings(
      folder?.trim() || null,
      Math.round(gigabytes * GB),
    ).then(() => {
      announce('Download settings saved.');
      setFolder(undefined);
      refresh();
    }, fail);
  }

  return (
    <section aria-label="Download settings">
      <h3>Downloads</h3>
      <p>
        {formatBytes(downloads.usedBytes)} of{' '}
        {formatBytes(downloads.limitBytes)} used.
      </p>
      <TextField
        id="download-folder"
        label="Download folder"
        value={folder ?? downloads.folder ?? ''}
        onChange={setFolder}
      />
      <TextField
        id="download-limit"
        label="Storage limit in GB"
        value={limitText}
        onChange={setLimit}
      />
      <button type="button" onClick={save}>
        Save download settings
      </button>
      <ul
        className="settings__sources settings__downloads"
        aria-label="Downloads of all profiles"
      >
        {downloads.jobs.map(job => (
          <li key={job.id}>
            <span>{job.profile}</span>
            <DownloadRow job={job} />
            <button
              type="button"
              aria-label={`Remove ${job.title} of ${job.profile}`}
              onClick={() =>
                downloadRemove(job.id).then(() => {
                  announce(`${job.title} removed.`);
                  refresh();
                }, fail)
              }
            >
              Remove
            </button>
          </li>
        ))}
      </ul>
      <Announcer {...notice} />
    </section>
  );
}
