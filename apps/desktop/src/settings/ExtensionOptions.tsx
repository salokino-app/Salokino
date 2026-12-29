import { useState } from 'react';
import type { Installed, SettingField } from '../api/extensions';
import { TextField } from '../input/TextField';

type Values = Record<string, boolean | string>;

function TextSetting({
  field,
  onSave,
}: {
  field: SettingField;
  onSave: (value: string) => void;
}) {
  const [value, setValue] = useState(String(field.value));
  return (
    <>
      <TextField label={field.label} value={value} onChange={setValue} />
      <button
        type="button"
        aria-label={`Save ${field.label}`}
        onClick={() => onSave(value)}
      >
        Save
      </button>
    </>
  );
}

/** The settings an extension declares. Each change is saved at once. */
export function ExtensionOptions({
  extension,
  onSave,
}: {
  extension: Installed;
  onSave: (values: Values) => void;
}) {
  const current: Values = Object.fromEntries(
    extension.settings.map(field => [field.key, field.value]),
  );
  const save = (key: string, value: boolean | string) =>
    onSave({ ...current, [key]: value });
  return (
    <div role="group" aria-label={`Settings of ${extension.name}`}>
      {extension.settings.map(field => (
        <div key={field.key} className="settings__themes">
          {field.kind === 'boolean' && (
            <button
              type="button"
              aria-pressed={field.value === true}
              onClick={() => save(field.key, field.value !== true)}
            >
              {field.label} · {field.value === true ? 'On' : 'Off'}
            </button>
          )}
          {field.kind === 'choice' && (
            <>
              <p>{field.label}</p>
              {field.choices.map(choice => (
                <button
                  key={choice}
                  type="button"
                  aria-label={`${field.label}: ${choice}`}
                  aria-pressed={field.value === choice}
                  onClick={() => save(field.key, choice)}
                >
                  {field.value === choice && <span aria-hidden="true">✓ </span>}
                  {choice}
                </button>
              ))}
            </>
          )}
          {field.kind === 'text' && (
            <TextSetting
              field={field}
              onSave={value => save(field.key, value)}
            />
          )}
        </div>
      ))}
    </div>
  );
}
