import { useState, type KeyboardEvent } from "react";
import { ARROWS } from "../nav/spatial";
import { focusElement } from "../nav/focus";

const LETTERS = ["abcdefghij", "klmnopqrst", "uvwxyz-_.@", "1234567890"];
const SHIFTED = ["ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ:/+?", "!@#$%^&*()"];
const ACTIONS = ["Shift", "Space", "Erase", "Done"];
const NUMBERS = [
  ["1", "2", "3"],
  ["4", "5", "6"],
  ["7", "8", "9"],
  ["Erase", "0", "Cancel"],
];

interface Props {
  numeric: boolean;
  onInsert: (text: string) => void;
  onErase: () => void;
  onDone: () => void;
  onCancel: () => void;
  /** Down from the bottom row; without it the bottom row is a dead end. */
  onExit?: () => void;
  focusField: () => void;
}

export function OnScreenKeyboard({
  numeric,
  onInsert,
  onErase,
  onDone,
  onCancel,
  onExit,
  focusField,
}: Props) {
  const [shifted, setShifted] = useState(false);
  const rows = numeric
    ? NUMBERS
    : [...(shifted ? SHIFTED : LETTERS).map((row) => [...row]), ACTIONS];

  function press(key: string) {
    switch (key) {
      case "Shift":
        return setShifted(!shifted);
      case "Erase":
        return onErase();
      case "Done":
        return onDone();
      case "Cancel":
        return onCancel();
      default:
        onInsert(key === "Space" ? " " : key);
    }
  }

  function navigate(event: KeyboardEvent<HTMLDivElement>) {
    const direction = ARROWS[event.key];
    if (!direction || !(event.target instanceof HTMLButtonElement)) return;
    event.preventDefault();
    const row = event.target.parentElement!;
    const buttons = Array.from(row.querySelectorAll("button"));
    const column = buttons.indexOf(event.target);
    if (direction === "left" || direction === "right") {
      const next = buttons[column + (direction === "left" ? -1 : 1)];
      if (next) focusElement(next);
      return;
    }
    const adjacent =
      direction === "up" ? row.previousElementSibling : row.nextElementSibling;
    if (!adjacent) {
      if (direction === "up") focusField();
      else if (direction === "down") onExit?.();
      return;
    }
    const next = adjacent.querySelectorAll("button");
    const index = Math.floor(((column + 0.5) * next.length) / buttons.length);
    focusElement(next[index]);
  }

  return (
    <div
      className="entry-keys"
      role="group"
      aria-label={numeric ? "Number pad" : "On-screen keyboard"}
      onKeyDown={navigate}
    >
      {rows.map((row, r) => (
        <div className="entry-keys__row" key={r}>
          {row.map((key, c) => (
            <button
              type="button"
              key={c}
              aria-pressed={key === "Shift" ? shifted : undefined}
              onClick={() => press(key)}
            >
              {key}
            </button>
          ))}
        </div>
      ))}
    </div>
  );
}
