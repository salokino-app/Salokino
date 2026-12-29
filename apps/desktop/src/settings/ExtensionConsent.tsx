import { Announcer } from '../Announcer';
import { extensionInstall, type Preview } from '../api/extensions';
import { FormDialog } from './FormDialog';
import { describePermission } from './permissions';

/** What the package asks for, shown before anything of it runs. */
export function ExtensionConsent({
  preview,
  onInstalled,
  onClose,
}: {
  preview: Preview;
  onInstalled: (message: string) => void;
  onClose: () => void;
}) {
  const update = preview.installedVersion !== null;
  const added = new Set(update ? preview.newPermissions : []);
  const lines = preview.permissions.map(
    permission =>
      (added.has(permission) ? 'New: ' : '') + describePermission(permission),
  );
  const title = update
    ? `Update ${preview.name} to ${preview.version}?`
    : `Install ${preview.name} ${preview.version}?`;
  const asks = lines.length
    ? `It asks to: ${lines.join('; ')}.`
    : 'It asks for no permission.';
  return (
    <FormDialog
      title={title}
      description={`${preview.description} By ${preview.author}.`}
      submitLabel="Allow and install"
      onClose={onClose}
      onSubmit={async () => {
        onInstalled(
          await extensionInstall(preview.sha256, preview.permissions),
        );
      }}
    >
      {lines.length ? (
        <>
          <p>It asks to:</p>
          <ul>
            {lines.map(line => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </>
      ) : (
        <p>{asks}</p>
      )}
      <Announcer id={0} message={`${title} ${asks}`} />
    </FormDialog>
  );
}
