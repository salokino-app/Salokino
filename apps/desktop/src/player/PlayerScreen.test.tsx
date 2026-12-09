import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { PlayerState } from "../api/player";
import { BAR_HIDE_MS, PlayerScreen } from "./PlayerScreen";

const api = vi.hoisted(() => ({
  emit: (_state: PlayerState) => {},
  chooseNext: vi.fn(() => Promise.resolve()),
  playerLoad: vi.fn(() => Promise.resolve()),
  playerSeek: vi.fn(() => Promise.resolve()),
  playerStop: vi.fn(() => Promise.resolve()),
  playerTogglePause: vi.fn(() => Promise.resolve()),
}));

vi.mock("../api/player", () => ({
  playerLoad: api.playerLoad,
  chooseNext: api.chooseNext,
  playerSeek: api.playerSeek,
  playerStop: api.playerStop,
  playerTogglePause: api.playerTogglePause,
  onPlayerState: vi.fn((handler: (state: PlayerState) => void) => {
    api.emit = handler;
    return Promise.resolve(() => {});
  }),
}));

const fullscreen = vi.hoisted(() => ({ value: false, set: vi.fn() }));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isFullscreen: () => Promise.resolve(fullscreen.value),
    setFullscreen: (value: boolean) => {
      fullscreen.set(value);
      fullscreen.value = value;
      return Promise.resolve();
    },
  }),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve()) }));

async function renderPlayer(onBack = vi.fn()) {
  const view = render(<PlayerScreen path="/videos/film.mkv" title="film" onBack={onBack} />);
  await act(async () => {});
  return { ...view, onBack };
}

describe("PlayerScreen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    fullscreen.value = false;
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("neither loads nor enters full screen when closed right away", async () => {
    const view = render(<PlayerScreen path="/videos/film.mkv" title="film" onBack={vi.fn()} />);
    view.unmount();
    await act(async () => {});
    expect(api.playerLoad).not.toHaveBeenCalled();
    expect(api.playerStop).toHaveBeenCalled();
    expect(fullscreen.set).not.toHaveBeenCalled();
  });

  it("loads the file and enters full screen", async () => {
    await renderPlayer();
    expect(api.playerLoad).toHaveBeenCalledWith("/videos/film.mkv");
    expect(fullscreen.set).toHaveBeenCalledWith(true);
  });

  it("shows the title, position and duration", async () => {
    await renderPlayer();
    act(() => {
      api.emit({ name: "duration", value: 5400 });
      api.emit({ name: "time-pos", value: 75 });
    });
    expect(screen.getByText("film")).toBeInTheDocument();
    expect(screen.getByText("1:15 / 1:30:00")).toBeInTheDocument();
  });

  it("maps keys to pause and seeks", async () => {
    await renderPlayer();
    fireEvent.keyDown(window, { key: " " });
    fireEvent.keyDown(window, { key: "ArrowRight" });
    fireEvent.keyDown(window, { key: "ArrowDown" });
    expect(api.playerTogglePause).toHaveBeenCalledTimes(1);
    expect(api.playerSeek).toHaveBeenNthCalledWith(1, 10);
    expect(api.playerSeek).toHaveBeenNthCalledWith(2, -60);
  });

  it("ignores key repeats except for seeks", async () => {
    const onBack = vi.fn();
    await renderPlayer(onBack);
    fireEvent.keyDown(window, { key: "Enter", repeat: true });
    fireEvent.keyDown(window, { key: "Escape", repeat: true });
    expect(api.playerTogglePause).not.toHaveBeenCalled();
    expect(onBack).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "ArrowRight", repeat: true });
    expect(api.playerSeek).toHaveBeenCalledWith(10);
  });

  it("moves focus to the player and ignores shortcuts with modifiers", async () => {
    await renderPlayer();
    expect(screen.getByRole("region")).toHaveFocus();
    fireEvent.keyDown(window, { key: "ArrowLeft", altKey: true });
    fireEvent.keyDown(window, { key: " ", ctrlKey: true });
    fireEvent.keyDown(window, { key: "ArrowUp", metaKey: true });
    expect(api.playerSeek).not.toHaveBeenCalled();
    expect(api.playerTogglePause).not.toHaveBeenCalled();
  });

  it("hides the bar while playing and shows it again on a key", async () => {
    vi.useFakeTimers();
    await renderPlayer();
    const bar = screen.getByTestId("player-bar");
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS));
    expect(bar).toHaveClass("player__bar--hidden");
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(bar).not.toHaveClass("player__bar--hidden");
  });

  it("keeps the bar while paused", async () => {
    vi.useFakeTimers();
    await renderPlayer();
    act(() => api.emit({ name: "pause", value: true }));
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS * 2));
    expect(screen.getByTestId("player-bar")).not.toHaveClass("player__bar--hidden");
  });

  it("shows the bar again when mpv pauses by itself", async () => {
    vi.useFakeTimers();
    await renderPlayer();
    const bar = screen.getByTestId("player-bar");
    act(() => vi.advanceTimersByTime(BAR_HIDE_MS));
    expect(bar).toHaveClass("player__bar--hidden");
    act(() => api.emit({ name: "pause", value: true }));
    expect(bar).not.toHaveClass("player__bar--hidden");
  });

  it("ignores an error from the previous video", async () => {
    await renderPlayer();
    act(() => api.emit({ name: "error", value: "late failure of the last video" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: " " });
    expect(api.playerTogglePause).toHaveBeenCalled();
  });

  it("does not announce a seek after the player closes", async () => {
    vi.useFakeTimers();
    const { unmount } = await renderPlayer();
    // jsdom defers a selection update after the focus; let it run.
    vi.advanceTimersByTime(0);
    fireEvent.keyDown(window, { key: "ArrowRight" });
    await act(async () => {});
    unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("announces only the last of several quick seeks", async () => {
    vi.useFakeTimers();
    await renderPlayer();
    fireEvent.keyDown(window, { key: "ArrowRight" });
    fireEvent.keyDown(window, { key: "ArrowRight", repeat: true });
    await act(async () => {});
    vi.mocked(invoke).mockClear();
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    const spoken = vi.mocked(invoke).mock.calls.filter(([name]) => name === "announce");
    expect(spoken).toHaveLength(1);
  });

  it("shows an error for an unreadable file and still goes back", async () => {
    const { onBack } = await renderPlayer();
    act(() => api.emit({ name: "started" }));
    act(() => api.emit({ name: "error", value: "loading failed" }));
    expect(screen.getByRole("alert")).toHaveTextContent("This video cannot be played.");
    fireEvent.keyDown(window, { key: " " });
    expect(api.playerTogglePause).not.toHaveBeenCalled();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(onBack).toHaveBeenCalled();
  });

  it("lets a remote choose or cancel the pending episode", async () => {
    await renderPlayer();
    act(() => api.emit({ name: "up-next", value: { path: "/videos/Episode 2.mp4", seconds: 10, session: 8 } }));
    expect(screen.getByRole("button", { name: "Play now" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Enter" });
    expect(api.chooseNext).toHaveBeenCalledWith(8, true);
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
    fireEvent.keyDown(window, { key: "Enter" });
    expect(api.chooseNext).toHaveBeenCalledWith(8, false);
    act(() => api.emit({ name: "playing-item", value: "/videos/Episode 2.mp4" }));
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    expect(screen.getByRole("region", {name: "Player: Episode 2"})).toHaveFocus();
    expect(api.playerLoad).toHaveBeenCalledTimes(1);
  });

  it("stops playback and leaves full screen when closed", async () => {
    const { unmount } = await renderPlayer();
    unmount();
    expect(api.playerStop).toHaveBeenCalled();
    expect(fullscreen.set).toHaveBeenLastCalledWith(false);
  });
});
