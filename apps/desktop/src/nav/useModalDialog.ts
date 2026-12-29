import { useCallback, useEffect, useRef, type RefObject } from 'react';
import { focusElement, focusables, isComposing } from './focus';
import { BACK_KEYS } from './spatial';

/**
 * Opens and closes a `<dialog>` the way a remote needs it (#31): the focus
 * moves into the dialog, Tab and the arrows stay inside, Back closes it, and
 * the focus returns to the element that opened it.
 *
 * With `onStay`, Back leaves the dialog open and calls it instead.
 */
export function useModalDialog(
  ref: RefObject<HTMLDialogElement | null>,
  onStay?: () => void,
) {
  const stay = useRef(onStay);
  useEffect(() => {
    stay.current = onStay;
  }, [onStay]);
  const opener = useRef<HTMLElement | null>(null);

  const restore = useCallback(() => {
    const element = opener.current;
    opener.current = null;
    if (element?.isConnected) focusElement(element);
  }, []);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (isComposing(event)) return;
      if (event.key === 'Tab') {
        const items = focusables(dialog);
        if (items.length === 0) return;
        const first = items[0];
        const last = items[items.length - 1];
        const active = document.activeElement;
        if (event.shiftKey && (active === first || !dialog.contains(active))) {
          event.preventDefault();
          focusElement(last);
        } else if (
          !event.shiftKey &&
          (active === last || !dialog.contains(active))
        ) {
          event.preventDefault();
          focusElement(first);
        }
      } else if (BACK_KEYS.includes(event.key)) {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        // Backspace erases text in a field.
        if (
          event.key === 'Backspace' &&
          document.activeElement?.matches(
            'input:not([data-entry-idle]), textarea',
          )
        )
          return;
        event.preventDefault();
        // A held key must not close the dialog under this one as well.
        if (event.repeat) return;
        if (stay.current) return stay.current();
        dialog.close();
        restore();
      }
    };
    // Also runs when the dialog is closed by the browser or by a form.
    dialog.addEventListener('keydown', onKey);
    dialog.addEventListener('close', restore);
    return () => {
      dialog.removeEventListener('keydown', onKey);
      dialog.removeEventListener('close', restore);
    };
  }, [ref, restore]);

  const show = useCallback(() => {
    const dialog = ref.current;
    if (!dialog) return;
    const active = document.activeElement;
    opener.current =
      active instanceof HTMLElement && active !== document.body ? active : null;
    dialog.showModal();
    const first =
      dialog.querySelector<HTMLElement>('[autofocus]') ?? focusables(dialog)[0];
    if (first) focusElement(first);
  }, [ref]);

  const close = useCallback(() => {
    ref.current?.close();
    restore();
  }, [ref, restore]);

  return { show, close };
}
