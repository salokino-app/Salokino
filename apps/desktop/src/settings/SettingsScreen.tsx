import { useEffect, useRef } from 'react';
import { authSignOut } from '../api/auth';
import type { Profile } from '../api/profiles';
import { AdminArea } from './AdminArea';
import { AutoplaySetting } from './AutoplaySetting';
import { CredentialStorage } from './CredentialStorage';
import { DownloadSettings } from './DownloadSettings';
import { MyPin } from './MyPin';
import { PodcastsSettings } from './PodcastsSettings';
import { ProfilesSettings } from './ProfilesSettings';
import { SourcesSettings } from './SourcesSettings';

/** Settings of the active profile, and for admins those of the installation. */
export function SettingsScreen({
  profile,
  onBack,
}: {
  profile?: Profile;
  onBack: () => void;
}) {
  const heading = useRef<HTMLHeadingElement>(null);

  // The screen replaced the one holding the focus: announce it by focusing its title.
  useEffect(() => heading.current?.focus(), []);
  // The admin session lasts for one visit.
  useEffect(
    () => () => {
      void authSignOut()?.catch(() => {});
    },
    [],
  );

  return (
    <section className="settings" aria-label="Settings">
      <h2 ref={heading} tabIndex={-1}>
        Settings
      </h2>
      <button type="button" onClick={onBack}>
        Back
      </button>
      <AutoplaySetting />
      {profile && <MyPin profile={profile} />}
      {profile?.role === 'admin' && (
        <AdminArea hasPin={profile.hasPin}>
          <SourcesSettings />
          <PodcastsSettings />
          <DownloadSettings />
          <ProfilesSettings />
          <CredentialStorage />
        </AdminArea>
      )}
      <p>
        This product uses the TMDB API but is not endorsed or certified by TMDB.
      </p>
    </section>
  );
}
