import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

let emitUptime: (seconds: number) => void = () => {};

vi.mock("./player/VideoList", () => ({
  VideoList: (props: {
    query: string;
    onQueryChange: (query: string) => void;
    onPlay: (path: string, title: string) => void;
  }) => (
    <>
      <input
        aria-label="Search"
        value={props.query}
        onChange={(event) => props.onQueryChange(event.target.value)}
      />
      <button type="button" data-nav-id="refresh">
        Refresh
      </button>
      <button type="button" data-nav-id="video" data-nav-default>
        Video
      </button>
      <button onClick={() => props.onPlay("/v.mkv", "V")}>Play</button>
    </>
  ),
}));
vi.mock("./player/PlayerScreen", () => ({
  PlayerScreen: ({ onBack }: { onBack: () => void }) => (
    <button onClick={onBack}>Close player</button>
  ),
}));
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

  it("focuses the first video on launch, not the first button", async () => {
    render(<App />);
    expect(screen.getByRole("button", { name: "Video" })).toHaveFocus();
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

  it("keeps the video search after watching a video", async () => {
    render(<App />);
    fireEvent.change(screen.getByLabelText("Search"), { target: { value: "sin" } });
    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    fireEvent.click(screen.getByRole("button", { name: "Close player" }));
    expect(screen.getByLabelText("Search")).toHaveValue("sin");
    await screen.findByText("Placeholder 0.1.0");
  });
});
