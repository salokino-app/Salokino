import { FormDialog } from './FormDialog';

/** Shows a new recovery code, which cannot be read again. */
export function RecoveryCode({
  code,
  onClose,
}: {
  code: string;
  onClose: () => void;
}) {
  return (
    <FormDialog
      title="Recovery code"
      description={`Write it down and keep it safe: ${code}. It replaces a forgotten admin PIN once, and is not shown again.`}
      submitLabel="I wrote it down"
      onClose={onClose}
      onSubmit={async () => {}}
    />
  );
}
