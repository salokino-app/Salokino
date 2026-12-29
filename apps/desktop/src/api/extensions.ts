import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Preview {
  sha256: string;
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  permissions: string[];
  newPermissions: string[];
  installedVersion: string | null;
}

export interface CatalogItem {
  file: string;
  id: string;
  name: string;
  version: string;
  description: string;
  installedVersion: string | null;
}

export interface SettingField {
  key: string;
  label: string;
  kind: 'boolean' | 'text' | 'choice';
  choices: string[];
  value: boolean | string;
}

export interface Installed {
  id: string;
  name: string;
  version: string;
  description: string;
  enabled: boolean;
  disabledReason: 'user' | 'failures' | null;
  permissions: string[];
  settings: SettingField[];
  problem: string | null;
}

export type TileBody =
  | { kind: 'text'; text: string }
  | { kind: 'value'; label: string; value: string }
  | { kind: 'list'; items: string[] }
  | { kind: 'image'; url: string; alt: string }
  | { kind: 'countdown'; label: string; remaining_ms: number };

export interface Widget {
  id: string;
  name: string;
  tile: {
    title: string;
    body: TileBody;
    actions: { id: string; label: string }[];
  } | null;
  error: string | null;
}

export const extensionList = () => invoke<Installed[]>('extension_list');
export const extensionCatalog = (folder: string) =>
  invoke<CatalogItem[]>('extension_catalog', { folder });
export const extensionInspectFile = (path: string) =>
  invoke<Preview>('extension_inspect_file', { path });
export const extensionInspectListed = (folder: string, file: string) =>
  invoke<Preview>('extension_inspect_listed', { folder, file });
export const extensionInstall = (sha256: string, approved: string[]) =>
  invoke<string>('extension_install', { sha256, approved });
export const extensionSetEnabled = (id: string, enabled: boolean) =>
  invoke<string>('extension_set_enabled', { id, enabled });
export const extensionConfigure = (
  id: string,
  values: Record<string, boolean | string>,
) => invoke<string>('extension_configure', { id, values });
export const extensionUninstall = (id: string) =>
  invoke<string>('extension_uninstall', { id });

export const extensionWidgets = () => invoke<Widget[]>('extension_widgets');
export const extensionWidgetAction = (id: string, action: string) =>
  invoke<Widget>('extension_widget_action', { id, action });
export const extensionArtwork = (id: string, url: string) =>
  invoke<ArrayBuffer>('extension_artwork', { id, url });

/** The payload is a sentence to announce, or empty. */
export const onExtensionsChanged = (changed: (message: string) => void) =>
  listen<string>('extensions-changed', event => changed(event.payload));
export const onWidgetsChanged = (changed: () => void) =>
  listen('extension-widgets', changed);

export interface Source {
  id: string;
  name: string;
}

export interface SourceItem {
  id: string;
  title: string;
  year: number | null;
  description: string | null;
  artwork_url: string | null;
}

export const extensionSources = () => invoke<Source[]>('extension_sources');
export const extensionSourceList = (id: string) =>
  invoke<{ items: SourceItem[]; next: string | null }>(
    'extension_source_list',
    { id },
  );
/** Resolves and plays an item; returns the attribution to show. */
export const extensionSourcePlay = (id: string, item: string) =>
  invoke<{ text: string; url: string | null }>('extension_source_play', {
    id,
    item,
  });

export interface SeriesInfo {
  extension: string;
  title: string;
  summary: string | null;
  artworkUrl: string | null;
  cast: string[];
  episodeTitle: string | null;
  episodeSummary: string | null;
  attribution: string;
  attributionUrl: string | null;
}

export const extensionSeriesInfo = (path: string) =>
  invoke<{ info: SeriesInfo | null; error: string | null }>(
    'extension_series_info',
    { path },
  );
