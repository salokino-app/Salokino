import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { beforeAll, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { NavScreen } from "../nav/NavScreen";
import { TextField } from "./TextField";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() => Promise.resolve()),
}));

function setup(kind: "text" | "password" | "pin" = "text", initial = "") {
  const confirm = vi.fn();
  const back = vi.fn();
  function Form() {
    const [value, setValue] = useState(initial);
    return (
      <NavScreen name="entry-test" onBack={back}>
        <TextField
          kind={kind}
          label="Entry"
          value={value}
          onChange={setValue}
          onConfirm={confirm}
        />
        <button>Next</button>
      </NavScreen>
    );
  }
  render(<Form />);
  return {
    field: screen.getByLabelText<HTMLInputElement>("Entry"),
    confirm,
    back,
  };
}

const button = (name: string) =>
  screen.getByRole("button", { name });
const press = (key: string) =>
  fireEvent.keyDown(document.activeElement!, { key });

it("moves within the keyboard, changes case, inserts a space, erases and confirms", () => {
  const { field, confirm } = setup();
  press("Enter");
  expect(button("a")).toHaveFocus();
  press("ArrowRight");
  expect(button("b")).toHaveFocus();
  press("ArrowDown");
  expect(button("l")).toHaveFocus();
  fireEvent.click(document.activeElement!);
  fireEvent.click(button("Shift"));
  expect(button("Shift")).toHaveAttribute("aria-pressed", "true");
  for (const key of ["A", ":", "/", "Space", "B", "Erase"])
    fireEvent.click(button(key));
  expect(field).toHaveValue("lA:/ ");
  fireEvent.click(button("Done"));
  expect(confirm).toHaveBeenCalledWith("lA:/ ");
  expect(field).toHaveFocus();
  expect(screen.queryByRole("group")).toBeNull();
});

it("erases with Back and cancels an empty edit, restoring the original value", () => {
  const { field, confirm, back } = setup("text", "é");
  press("Enter");
  press("BrowserBack");
  expect(field).toHaveValue("");
  press("GoBack");
  expect(field).toHaveValue("é");
  expect(confirm).not.toHaveBeenCalled();
  expect(back).not.toHaveBeenCalled();
  expect(field).toHaveFocus();
});

it("preserves physical input and replaces a selection without exposing a password", () => {
  const { field } = setup("password");
  fireEvent.change(field, { target: { value: "private" } });
  field.setSelectionRange(1, 7);
  press("Enter");
  fireEvent.click(button("a"));
  expect(field).toHaveValue("pa");
  expect(field).toHaveAttribute("type", "password");
  expect(invoke).toHaveBeenCalledWith("announce", {
    text: "Entry, 2 characters.",
  });
  expect(screen.queryByText("private")).toBeNull();
});

it("offers twelve numeric pad keys and submits the fourth digit once", () => {
  const { field, confirm } = setup("pin");
  press("Enter");
  const pad = screen.getByRole("group", { name: "Number pad" });
  expect(within(pad).getAllByRole("button")).toHaveLength(12);
  for (const digit of ["1", "Erase", "0", "2", "3"])
    fireEvent.click(button(digit));
  expect(confirm).not.toHaveBeenCalled();
  fireEvent.click(button("4"));
  expect(confirm).toHaveBeenCalledExactlyOnceWith("0234");
  expect(field).toHaveAttribute("type", "password");
  expect(screen.queryByRole("group")).toBeNull();
});

it("accepts physical PIN digits, rejects letters and cancels with the pad", () => {
  const { field, confirm } = setup("pin");
  fireEvent.change(field, { target: { value: "a" } });
  expect(field).toHaveValue("");
  fireEvent.change(field, { target: { value: "01" } });
  fireEvent.click(button("Cancel"));
  expect(field).toHaveValue("");
  act(() => field.select());
  fireEvent.change(field, { target: { value: "0123" } });
  expect(confirm).toHaveBeenCalledExactlyOnceWith("0123");
});

// jsdom has no layout: boxes are stacked in document order.
beforeAll(() => {
  HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
    const index = Array.from(document.querySelectorAll("*")).indexOf(this);
    return new DOMRect(0, index * 100, 80, 80);
  };
});

it("only focuses the field with the arrows and starts editing on Enter", () => {
  const { field } = setup();
  expect(field).toHaveFocus();
  expect(screen.queryByRole("group")).toBeNull();
  expect(screen.getByText("Press Enter to type")).toBeInTheDocument();
  press("ArrowDown");
  expect(button("Next")).toHaveFocus();
  press("ArrowUp");
  expect(field).toHaveFocus();
  press("Enter");
  expect(screen.getByRole("group")).toBeInTheDocument();
  expect(screen.queryByText("Press Enter to type")).toBeNull();
});

it("starts editing on a click", () => {
  const { field } = setup();
  fireEvent.click(field);
  expect(screen.getByRole("group")).toBeInTheDocument();
});

it("leaves the keyboard downward from the bottom row, keeping the value", () => {
  const { field, confirm } = setup();
  press("Enter");
  fireEvent.click(button("x"));
  press("ArrowUp");
  expect(field).toHaveFocus();
  act(() => button("Shift").focus());
  press("ArrowDown");
  expect(screen.queryByRole("group")).toBeNull();
  expect(field).toHaveValue("x");
  expect(confirm).toHaveBeenCalledWith("x");
  expect(button("Next")).toHaveFocus();
});

it("announces that a full PIN cannot take more digits", () => {
  const { field } = setup("pin", "0123");
  fireEvent.click(field);
  fireEvent.click(button("5"));
  expect(field).toHaveValue("0123");
  expect(invoke).toHaveBeenCalledWith("announce", {
    text: "PIN is full, erase a digit first.",
  });
});
