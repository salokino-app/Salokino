import { describe, expect, it } from "vitest";
import { playerAction } from "./keys";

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
});
