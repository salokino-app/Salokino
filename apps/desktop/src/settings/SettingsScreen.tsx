import { useEffect, useRef } from 'react';
import { authSignOut } from '../api/auth';
import type { Profile } from '../api/profiles';
import type { AccessibilityPreferences } from '../theme/useAccessibility';
import type { Appearance } from '../theme/useTheme';
import { AccessibilitySetting } from './AccessibilitySetting';
import { AdminArea } from './AdminArea';
import { AppearanceSetting } from './AppearanceSetting';
import { AutoplaySetting } from './AutoplaySetting';
import { CredentialStorage } from './CredentialStorage';
import { DefaultThemeSetting } from './DefaultThemeSetting';
import { ExtensionsSettings } from './ExtensionsSettings';
import { DownloadSettings } from './DownloadSettings';
import { MyPin } from './MyPin';
import { PodcastsSettings } from './PodcastsSettings';
import { ProfilesSettings } from './ProfilesSettings';
import { RemoteSettings } from './RemoteSettings';
import { SourcesSettings } from './SourcesSettings';

/** Settings of the active profile, and for admins those of the installation. */
export function SettingsScreen({
  profile,
  onBack,
  appearance,
  accessibility,
}: {
  profile?: Profile;
  onBack: () => void;
  appearance?: Appearance;
  accessibility?: AccessibilityPreferences;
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
      {appearance && <AppearanceSetting appearance={appearance} />}
      {accessibility && <AccessibilitySetting preferences={accessibility} />}
      {profile && <MyPin profile={profile} />}
      {profile?.role === 'admin' && (
        <AdminArea hasPin={profile.hasPin}>
          {appearance && <DefaultThemeSetting appearance={appearance} />}
          <SourcesSettings />
          <PodcastsSettings />
          <ExtensionsSettings />
          <DownloadSettings />
          <ProfilesSettings />
          <CredentialStorage />
          <RemoteSettings />
        </AdminArea>
      )}
      <p>
        This product uses the TMDB API but is not endorsed or certified by TMDB.
      </p>
    </section>
  );
}
