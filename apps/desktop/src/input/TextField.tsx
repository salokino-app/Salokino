import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { Announcer } from "../Announcer";
import { BACK_KEYS } from "../nav/spatial";
import { OnScreenKeyboard } from "./OnScreenKeyboard";

interface Props {
  id?: string;
  label: string;
  kind?: "text" | "search" | "password" | "pin";
  value: string;
  onChange: (value: string) => void;
  /** Called by Done, or immediately after the fourth PIN digit. */
  onConfirm?: (value: string) => void;
  error?: string;
  attempt?: number;
  /** Gets the focus when the screen opens, unless something else is remembered. */
  defaultFocus?: boolean;
}

export function TextField({
  id,
  label,
  kind = "text",
  value,
  onChange,
  onConfirm,
  error,
  attempt = 0,
  defaultFocus,
}: Props) {
  const generated = useId();
  const fieldId = id ?? generated;
  const input = useRef<HTMLInputElement>(null);
  const original = useRef(value);
  const [editing, setEditing] = useState(false);
  const [feedback, setFeedback] = useState({ id: 0, message: "" });
  const pin = kind === "pin";
  // Set by Enter (move to the keys once they are shown) and by leaving the
  // keyboard downward (move on once the keyboard is gone).
  const toKeys = useRef(false);
  const leaving = useRef(false);

  useEffect(() => {
    if (editing && toKeys.current) {
      toKeys.current = false;
      input.current?.parentElement?.querySelector("button")?.focus();
    } else if (!editing && leaving.current) {
      leaving.current = false;
      input.current?.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "ArrowDown",
          bubbles: true,
          cancelable: true,
        })
      );
    }
  }, [editing]);

  function announce(message: string) {
    setFeedback((previous) => ({ id: previous.id + 1, message }));
  }

  function begin() {
    original.current = value;
    setEditing(true);
  }

  function finish(next: string, confirm: boolean) {
    input.current?.focus();
    setEditing(false);
    announce(confirm ? `${label} confirmed.` : `${label} editing cancelled.`);
    if (confirm) onConfirm?.(next);
    else onChange(original.current);
  }

  function update(next: string) {
    if (pin && !/^\d{0,4}$/.test(next)) return;
    onChange(next);
    if (pin && next.length === 4) finish(next, true);
  }

  function replaceSelection(text: string, erase = false) {
    const field = input.current!;
    let start = field.selectionStart ?? value.length;
    let end = field.selectionEnd ?? start;
    if (erase && start === 0 && end === 0) start = end = value.length;
    if (erase && start === end) {
      const previous = Array.from(value.slice(0, start)).pop();
      start -= previous?.length ?? 0;
    }
    const next = value.slice(0, start) + text + value.slice(end);
    if (pin && next.length > 4) {
      announce("PIN is full, erase a digit first.");
      return;
    }
    field.setRangeText(text, start, end, "end");
    update(next);
    if (!(pin && next.length === 4)) {
      const count = Array.from(next).length;
      announce(
        `${label}, ${count} ${count === 1 ? "character" : "characters"}.`
      );
    }
  }

  function handleKey(event: KeyboardEvent<HTMLDivElement>) {
    if (
      event.nativeEvent.isComposing ||
      event.altKey ||
      event.ctrlKey ||
      event.metaKey
    )
      return;
    // A physical keyboard keeps native selection, caret and repeat behaviour,
    // including the first Backspace after confirming a nonempty field.
    if (event.key === "Backspace" && event.target === input.current && value) {
      if (!editing) begin();
      event.stopPropagation();
      return;
    }
    if (editing && BACK_KEYS.includes(event.key)) {
      // Capture before the containing dialog's native Back handler.
      event.preventDefault();
      if (event.repeat) return;
      if (value) replaceSelection("", true);
      else finish("", false);
    } else if (event.target === input.current && event.key === "Enter") {
      event.preventDefault();
      if (event.repeat) return;
      if (!editing) {
        toKeys.current = true;
        begin();
      } else event.currentTarget.querySelector("button")?.focus();
    }
  }

  return (
    <div
      className="text-entry"
      onKeyDownCapture={handleKey}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget))
          setEditing(false);
      }}
    >
      <label htmlFor={fieldId}>{label}</label>
      <input
        ref={input}
        id={fieldId}
        type={pin ? "password" : kind}
        data-entry-idle={editing ? undefined : ""}
        data-nav-default={defaultFocus ? "" : undefined}
        value={value}
        inputMode={pin ? "numeric" : undefined}
        maxLength={pin ? 4 : undefined}
        aria-invalid={error ? true : undefined}
        aria-describedby={
          error
            ? fieldId + "-error"
            : editing
              ? undefined
              : fieldId + "-hint"
        }
        onClick={() => {
          if (!editing) begin();
        }}
        onChange={(event) => {
          if (!editing) begin();
          update(event.target.value);
        }}
      />
      {!editing && (
        <p id={fieldId + "-hint"} className="text-entry__hint">
          Press Enter to type
        </p>
      )}
      <div id={fieldId + "-error"} hidden={!error}>
        <Announcer
          id={attempt}
          role="alert"
          message={error ?? ""}
          className="a11y__error"
        />
      </div>
      <Announcer {...feedback} />
      {editing && (
        <OnScreenKeyboard
          numeric={pin}
          onInsert={replaceSelection}
          onErase={() => replaceSelection("", true)}
          onDone={() => finish(value, true)}
          onCancel={() => finish("", false)}
          onExit={
            pin
              ? undefined
              : () => {
                  leaving.current = true;
                  finish(value, true);
                }
          }
          focusField={() => input.current?.focus()}
        />
      )}
    </div>
  );
}
