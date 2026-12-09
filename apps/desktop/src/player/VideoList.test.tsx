import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { playerVideos, type VideoLibrary } from "../api/player";
import { VideoList } from "./VideoList";
import * as library from "../api/library";
import type { ScanEvent } from "../api/library";

let emitScan: (event: ScanEvent) => void = () => {};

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

  it("keeps the result of the latest refresh when an older one finishes last", async () => {
    const pending: ((videos: VideoLibrary) => void)[] = [];
    vi.mocked(playerVideos).mockImplementation(
      () => new Promise<VideoLibrary>((resolve) => pending.push(resolve)),
    );
    render(<VideoList onPlay={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    const [first, second] = pending;
    await act(async () => second({ dirs: ["/v"], files: ["/v/New.mkv"] }));
    await act(async () => first({ dirs: ["/v"], files: ["/v/Old.mkv"] }));
    expect(screen.getByRole("button", { name: "New" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Old" })).toBeNull();
  });
});
