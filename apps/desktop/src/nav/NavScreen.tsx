import { useEffect, useLayoutEffect, useRef, type ReactNode } from 'react';
import {
  defaultItem,
  focusElement,
  focusables,
  isComposing,
  openDialog,
  recallFocus,
  rememberFocus,
} from './focus';
import { ARROWS, BACK_KEYS, findNext } from './spatial';

/** Elements that already do something on Enter, or use the arrows to type. */
const ACTIVATES_ON_ENTER = 'button, a[href], input, select, textarea, summary';
const TEXT_FIELD =
  'input:not([type=button], [type=submit], [type=checkbox], [type=radio]), textarea';

/**
 * One screen driven with the arrows, Enter and Back (#31).
 *
 * - Arrows move the focus to the closest focusable element in that direction,
 *   so rows and grids need no description. Inside an open dialog they stay in
 *   the dialog.
 * - Enter clicks the focused element.
 * - Back (Escape, Backspace, BrowserBack, GoBack) calls `onBack`.
 * - The focused item (tagged with `data-nav-id`) is remembered under `name`,
 *   so coming back to the screen focuses it again. If the focus is ever lost,
 *   for example because the focused item is removed, it moves to the nearest
 *   item left.
 * - With nothing remembered, the focus goes to the item tagged
 *   `data-nav-default`, else the first item.
 *
 * Do not use it around a screen with its own keys, such as the player.
 */
export function NavScreen({
  name,
  onBack,
  className,
  children,
}: {
  name: string;
  onBack?: () => void;
  className?: string;
  children: ReactNode;
}) {
  const root = useRef<HTMLDivElement>(null);
  // Cross-axis position kept while moving along one axis, like a TV keeps the
  // column when going down through rows of different lengths.
  const anchor = useRef<{ horizontal: boolean; value: number } | null>(null);
  const moving = useRef(false);
  const back = useRef(onBack);
  useEffect(() => {
    back.current = onBack;
  }, [onBack]);

  // Keeps the focus inside the screen and restores the remembered item.
  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return;
    let settling = false;
    // A remembered item that is not rendered yet (the list loads later): the
    // focus waits on `fallback` and moves once the item appears.
    let wanted = recallFocus(name);
    let fallback: HTMLElement | null = null;
    let movable = false;

    // Items and focused item at the last settle, to find the nearest survivor.
    let previous: HTMLElement[] = [];
    let last: HTMLElement | null = null;

    const focus = (target: HTMLElement) => {
      settling = true;
      focusElement(target);
      settling = false;
    };

    const settle = () => {
      if (openDialog()) return;
      const items = focusables(element);
      const remembered = wanted
        ? items.find(item => item.dataset.navId === wanted)
        : undefined;
      const active = document.activeElement;
      const inside = active instanceof HTMLElement && element.contains(active);
      if (remembered && (!inside || active === fallback)) {
        wanted = undefined;
        fallback = null;
        focus(remembered);
      } else if (!inside && items.length > 0) {
        const close = nearest(items);
        fallback = close ?? defaultItem(items) ?? items[0];
        // Only a default pick may still move when a better default loads.
        movable = !close;
        focus(fallback);
      } else if (movable && inside && active === fallback && !wanted) {
        // The default item can load after the first one got the focus.
        const preferred = defaultItem(items);
        if (preferred && preferred !== fallback) {
          fallback = preferred;
          movable = false;
          focus(preferred);
        }
      }
      if (
        document.activeElement instanceof HTMLElement &&
        element.contains(document.activeElement)
      ) {
        last = document.activeElement;
      }
      previous = items;
    };

    /** The surviving item closest to the lost one: its slot, else a neighbour. */
    const nearest = (items: HTMLElement[]): HTMLElement | undefined => {
      // The same item, rendered anew, for example by another layout.
      const id = last?.dataset.navId;
      const same = id && items.find(item => item.dataset.navId === id);
      if (same) return same;
      const index = last ? previous.indexOf(last) : -1;
      if (index < 0) return undefined;
      for (let step = 1; step < previous.length; step++) {
        for (const candidate of [
          previous[index + step],
          previous[index - step],
        ]) {
          if (candidate && items.includes(candidate)) return candidate;
        }
      }
      return undefined;
    };

    const onFocusIn = (event: FocusEvent) => {
      if (!moving.current) anchor.current = null;
      if (event.target instanceof HTMLElement) {
        last = event.target;
        previous = focusables(element);
      }
      if (settling) return;
      // The user moved: stop waiting for the remembered item.
      wanted = undefined;
      fallback = null;
      rememberFocus(name, event.target as Element);
    };

    settle();
    element.addEventListener('focusin', onFocusIn);
    const observer = new MutationObserver(settle);
    observer.observe(element, { childList: true, subtree: true });
    return () => {
      element.removeEventListener('focusin', onFocusIn);
      observer.disconnect();
    };
  }, [name]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (
        isComposing(event) ||
        event.defaultPrevented ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey
      )
        return;
      const scope = openDialog() ?? root.current;
      if (!scope) return;
      const target = event.target instanceof HTMLElement ? event.target : null;
      const typing = target?.matches(TEXT_FIELD) ?? false;

      const direction = ARROWS[event.key];
      if (direction) {
        // Left and Right move the caret in a text field.
        if (typing && (direction === 'left' || direction === 'right')) return;
        // Up and Down change the value of a select.
        if (
          target?.matches('select') &&
          (direction === 'up' || direction === 'down')
        )
          return;
        event.preventDefault();
        const items = focusables(scope);
        const active = document.activeElement;
        const current =
          active instanceof HTMLElement && items.includes(active)
            ? active
            : null;
        if (!current) {
          const first = defaultItem(items);
          if (first) focusElement(first);
          return;
        }
        const from = current.getBoundingClientRect();
        const horizontal = direction === 'left' || direction === 'right';
        if (anchor.current?.horizontal !== horizontal) {
          anchor.current = {
            horizontal,
            value: horizontal
              ? (from.top + from.bottom) / 2
              : (from.left + from.right) / 2,
          };
        }
        const next = findNext(
          from,
          items
            .filter(item => item !== current)
            .map(item => ({ item, rect: item.getBoundingClientRect() })),
          direction,
          anchor.current.value,
        );
        if (next) {
          moving.current = true;
          focusElement(next.item);
          moving.current = false;
        }
        return;
      }

      // A held key must not click or go back over and over. The browser also
      // clicks a button, or submits a form, on every repeated Enter.
      if (event.repeat) {
        if (event.key === 'Enter' && !target?.matches('textarea'))
          event.preventDefault();
        return;
      }

      if (event.key === 'Enter') {
        if (
          target &&
          !target.matches(ACTIVATES_ON_ENTER) &&
          scope.contains(target)
        ) {
          event.preventDefault();
          target.click();
        }
        return;
      }

      if (BACK_KEYS.includes(event.key)) {
        // Backspace erases text in a field; a dialog handles its own Back.
        if (
          typing &&
          event.key === 'Backspace' &&
          !target?.hasAttribute('data-entry-idle')
        )
          return;
        if (openDialog() || !back.current) return;
        event.preventDefault();
        back.current();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div ref={root} className={className} data-nav-screen={name}>
      {children}
    </div>
  );
}
