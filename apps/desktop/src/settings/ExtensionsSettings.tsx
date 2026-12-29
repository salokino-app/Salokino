import { useCallback, useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Announcer } from '../Announcer';
import {
  extensionCatalog,
  extensionConfigure,
  extensionInspectFile,
  extensionInspectListed,
  extensionList,
  extensionSetEnabled,
  extensionUninstall,
  onExtensionsChanged,
  type CatalogItem,
  type Installed,
  type Preview,
} from '../api/extensions';
import { errorMessage } from '../api/secrets';
import { ExtensionConsent } from './ExtensionConsent';
import { ExtensionOptions } from './ExtensionOptions';
import { FormDialog } from './FormDialog';
import { describePermission } from './permissions';

function state(extension: Installed) {
  if (extension.disabledReason === 'failures')
    return 'Disabled after repeated failures';
  if (!extension.enabled) return 'Disabled';
  return extension.problem ? 'Not running: ' + extension.problem : 'Enabled';
}

/** The extension manager, for admins. */
export function ExtensionsSettings() {
  const [installed, setInstalled] = useState<Installed[]>([]);
  const [catalog, setCatalog] = useState<{
    folder: string;
    items: CatalogItem[];
  } | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [removing, setRemoving] = useState<Installed | null>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const [error, setError] = useState({ id: 0, message: '' });

  const announce = useCallback((message: string) => {
    setError(previous => ({ ...previous, message: '' }));
    setNotice(previous => ({ id: previous.id + 1, message }));
  }, []);
  const fail = useCallback((reason: unknown) => {
    setError(previous => ({
      id: previous.id + 1,
      message: errorMessage(reason),
    }));
  }, []);
  const refresh = useCallback(() => {
    extensionList()
      .then(next => setInstalled(Array.isArray(next) ? next : []))
      .catch(fail);
  }, [fail]);
  useEffect(() => {
    const changed = onExtensionsChanged(refresh);
    refresh();
    return () => {
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [refresh]);

  const done = (message: string) => {
    announce(message);
    refresh();
    if (catalog) void openCatalog(catalog.folder);
  };
  const run = (action: Promise<string>) => action.then(done).catch(fail);

  const openCatalog = (folder: string) =>
    extensionCatalog(folder)
      .then(items => setCatalog({ folder, items }))
      .catch(fail);

  const chooseFile = () =>
    open({
      multiple: false,
      title: 'Choose an extension package',
      filters: [{ name: 'Extension package', extensions: ['zip'] }],
    })
      .then(async path => {
        if (typeof path === 'string')
          setPreview(await extensionInspectFile(path));
      })
      .catch(fail);
  const chooseCatalog = () =>
    open({ directory: true, title: 'Choose a catalogue folder' })
      .then(folder => {
        if (typeof folder === 'string') return openCatalog(folder);
      })
      .catch(fail);

  return (
    <section aria-label="Extensions settings">
      <h3>Extensions</h3>
      <button type="button" onClick={() => void chooseFile()}>
        Install from a file
      </button>
      <button type="button" onClick={() => void chooseCatalog()}>
        Open a catalogue folder
      </button>
      {error.message && (
        <Announcer
          id={error.id}
          role="alert"
          className="settings__error"
          message={error.message}
        />
      )}
      {catalog && (
        <ul className="settings__sources" aria-label="Catalogue">
          {catalog.items.map(item => (
            <li key={item.file}>
              <strong>{item.name}</strong> {item.version}. {item.description}
              {item.installedVersion && (
                <> Installed version: {item.installedVersion}.</>
              )}{' '}
              <button
                type="button"
                aria-label={`Review and install ${item.name} ${item.version}`}
                onClick={() =>
                  void extensionInspectListed(catalog.folder, item.file)
                    .then(setPreview)
                    .catch(fail)
                }
              >
                Review
              </button>
            </li>
          ))}
          {catalog.items.length === 0 && <li>This catalogue is empty.</li>}
        </ul>
      )}
      <ul className="settings__sources" aria-label="Installed extensions">
        {installed.map(extension => (
          <li key={extension.id}>
            <strong>{extension.name}</strong> {extension.version}.{' '}
            {state(extension)}.<p>{extension.description}</p>
            <p>
              Allowed:{' '}
              {extension.permissions.map(describePermission).join('; ') ||
                'nothing'}
              .
            </p>
            <button
              type="button"
              aria-label={`${extension.enabled ? 'Disable' : 'Enable'} ${extension.name}`}
              onClick={() =>
                void run(extensionSetEnabled(extension.id, !extension.enabled))
              }
            >
              {extension.enabled ? 'Disable' : 'Enable'}
            </button>
            <button
              type="button"
              aria-label={`Uninstall ${extension.name}`}
              onClick={() => setRemoving(extension)}
            >
              Uninstall
            </button>
            {extension.settings.length > 0 && (
              <ExtensionOptions
                extension={extension}
                onSave={values =>
                  void run(extensionConfigure(extension.id, values))
                }
              />
            )}
          </li>
        ))}
      </ul>
      {installed.length === 0 && <p>No extension installed.</p>}
      {preview && (
        <ExtensionConsent
          preview={preview}
          onInstalled={done}
          onClose={() => setPreview(null)}
        />
      )}
      {removing && (
        <FormDialog
          title={`Uninstall ${removing.name}?`}
          description="Its permissions, settings and stored data are deleted."
          submitLabel="Uninstall"
          onClose={() => setRemoving(null)}
          onSubmit={async () => done(await extensionUninstall(removing.id))}
        />
      )}
      <Announcer {...notice} />
    </section>
  );
}
