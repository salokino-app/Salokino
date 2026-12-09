import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { VideoList } from "./VideoList";
import * as library from "../api/library";
import { watchState } from "../api/watch";
import type { ScanEvent } from "../api/library";

let emitScan: (event: ScanEvent) => void = () => {};

vi.mock("../api/watch", () => ({
  watchState: vi.fn(() => Promise.resolve({
    profileId: 1, autoplay: true, progress: [], continueWatching: [],
  })),
  onWatchChanged: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("../api/player", () => ({
  playerVideos: vi.fn(() =>
    Promise.resolve({ dirs: ["/apps/videos"], files: ["/apps/videos/Sintel.mkv"] }),
  ),
}));

vi.mock("../api/library", () => ({
  onLibraryScan: vi.fn((handler: (event: ScanEvent) => void) => {
    emitScan = handler;
    return Promise.resolve(() => {});
  }),
  libraryMedia: vi.fn(() =>
    Promise.resolve([
      { id: 1, sourceId: 1, path: "/media/Films/Big Buck Bunny.mp4", kind: "video", sizeBytes: 1 },
    ]),
  ),
}));

describe("VideoList", () => {
  it("starts playback of the chosen video", async () => {
    const onPlay = vi.fn();
    render(<VideoList onPlay={onPlay} />);
    fireEvent.click(await screen.findByRole("button", { name: "Sintel" }));
    expect(onPlay).toHaveBeenCalledWith("/apps/videos/Sintel.mkv", "Sintel");
  });

  it("lists the videos of the library sources", async () => {
    const onPlay = vi.fn();
    render(<VideoList onPlay={onPlay} />);
    fireEvent.click(await screen.findByRole("button", { name: "Big Buck Bunny" }));
    expect(onPlay).toHaveBeenCalledWith("/media/Films/Big Buck Bunny.mp4", "Big Buck Bunny");
  });

  it("filters watched items and offers both resume and replay", async () => {
    const path = "/apps/videos/Sintel.mkv";
    const view = vi.mocked(watchState).mockResolvedValue({
      profileId: 1, autoplay: true,
      progress: [
        { path, positionMs: 65_000, finished: false, available: true },
        { path: "/media/Films/Big Buck Bunny.mp4", positionMs: 123000, finished: true, available: true },
      ],
      continueWatching: [{ path, available: true }],
    });
    try {
      const play = vi.fn();
      render(<VideoList onPlay={play} />);
      fireEvent.click(await screen.findByRole("button", { name: "Sintel · Resume from 1:00" }));
      expect(play).toHaveBeenLastCalledWith(path, "Sintel");
      fireEvent.click(screen.getByRole("button", { name: "Play Sintel from start" }));
      expect(play).toHaveBeenLastCalledWith(path, "Sintel", true);
      fireEvent.click(screen.getByRole("button", { name: "Watched" }));
      expect(screen.queryByText(/Resume from/)).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Big Buck Bunny · Watched" })).toBeVisible();
      fireEvent.click(screen.getByRole("button", { name: "Unwatched" }));
      expect(screen.queryByText("Big Buck Bunny · Watched")).not.toBeInTheDocument();
    } finally {
      view.mockResolvedValue({profileId: 1, autoplay: true, progress: [], continueWatching: []});
    }
  });

  it("reloads the library when a scan is done", async () => {
    render(<VideoList onPlay={() => {}} />);
    await screen.findByRole("button", { name: "Sintel" });
    const calls = vi.mocked(library.libraryMedia).mock.calls.length;
    act(() => emitScan({ sourceId: 1, state: "progress", scanned: 1, report: null, message: null }));
    expect(library.libraryMedia).toHaveBeenCalledTimes(calls);
    act(() => emitScan({ sourceId: 1, state: "done", scanned: 1, report: null, message: null }));
    expect(library.libraryMedia).toHaveBeenCalledTimes(calls + 1);
  });

  it("keeps the videos folder list when only the library fails", async () => {
    vi.mocked(library.libraryMedia).mockRejectedValueOnce("database locked");
    render(<VideoList onPlay={() => {}} />);
    expect(await screen.findByText("Library error: database locked")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sintel" })).toBeInTheDocument();
  });
});
