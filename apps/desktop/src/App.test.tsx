import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

let emitUptime: (seconds: number) => void = () => {};

vi.mock("./api/player", () => ({
  onPlayerState: vi.fn(() => Promise.resolve(() => {})),
  playerSnapshot: vi.fn(() => Promise.resolve([])),
}));
vi.mock("./player/VideoList", () => ({ VideoList: () => null }));
vi.mock("./api/library", () => ({
  librarySources: vi.fn(() => Promise.resolve([])),
  onLibraryScan: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("./A11ySpike", () => ({ A11ySpike: () => null }));

vi.mock("./api/app", () => ({
  getAppInfo: vi.fn(() => Promise.resolve({ name: "Placeholder", version: "0.1.0" })),
  onUptime: vi.fn((handler: (seconds: number) => void) => {
    emitUptime = handler;
    return Promise.resolve(() => {});
  }),
}));

describe("App", () => {
  beforeEach(() => {
    emitUptime = () => {};
  });

  it("shows Hello World as the main heading", async () => {
    render(<App />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Hello World");
    await screen.findByText("Placeholder 0.1.0");
  });

  it("shows the app info returned by the Rust command", async () => {
    render(<App />);
    expect(await screen.findByText("Placeholder 0.1.0")).toBeInTheDocument();
    expect(document.title).toBe("Placeholder");
  });

  it("updates the uptime when Rust emits the event", async () => {
    render(<App />);
    await screen.findByText("Placeholder 0.1.0");
    act(() => emitUptime(42));
    expect(screen.getByText("Running for 42 s")).toBeInTheDocument();
  });

  it("moves the focus to the Sources heading, then back to Settings", async () => {
    render(<App />);
    await screen.findByText("Placeholder 0.1.0");
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(screen.getByRole("button", { name: "Settings" })).toHaveFocus();
    fireEvent.click(document.activeElement!);
    expect(screen.getByRole("heading", { name: "Sources" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("button", { name: "Settings" })).toHaveFocus();
  });
});
