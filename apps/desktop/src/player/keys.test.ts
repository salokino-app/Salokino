import { describe, expect, it } from "vitest";
import { menuAction, playerAction } from "./keys";

describe("playerAction", () => {
  it("toggles pause with Space and Enter", () => {
    expect(playerAction(" ")).toEqual({ type: "toggle-pause" });
    expect(playerAction("Enter")).toEqual({ type: "toggle-pause" });
  });

  it("seeks 10 s with Left and Right, 1 min with Down and Up", () => {
    expect(playerAction("ArrowLeft")).toEqual({ type: "seek", seconds: -10 });
    expect(playerAction("ArrowRight")).toEqual({ type: "seek", seconds: 10 });
    expect(playerAction("ArrowDown")).toEqual({ type: "seek", seconds: -60 });
    expect(playerAction("ArrowUp")).toEqual({ type: "seek", seconds: 60 });
  });

  it("goes back with Escape, Backspace and remote Back keys", () => {
    for (const key of ["Escape", "Backspace", "BrowserBack", "GoBack"]) {
      expect(playerAction(key)).toEqual({ type: "back" });
    }
  });

  it("ignores other keys", () => {
    expect(playerAction("a")).toBeNull();
  });

  it("opens the track menu with T", () => {
    expect(playerAction("t")).toEqual({ type: "tracks" });
  });
});

describe("menuAction", () => {
  it("moves with Up and Down, chooses with Enter and Space", () => {
    expect(menuAction("ArrowDown")).toEqual({ type: "move", step: 1 });
    expect(menuAction("ArrowUp")).toEqual({ type: "move", step: -1 });
    expect(menuAction("Enter")).toEqual({ type: "select" });
    expect(menuAction(" ")).toEqual({ type: "select" });
  });

  it("closes with Escape and remote Back keys", () => {
    for (const key of ["Escape", "Backspace", "BrowserBack", "GoBack", "t"]) {
      expect(menuAction(key)).toEqual({ type: "close" });
    }
  });

  it("ignores other keys", () => {
    expect(menuAction("ArrowLeft")).toBeNull();
  });
});
