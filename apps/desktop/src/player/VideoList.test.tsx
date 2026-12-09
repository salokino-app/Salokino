import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { playerVideos, type VideoLibrary } from "../api/player";
import { VideoList } from "./VideoList";
import * as library from "../api/library";
import type { ScanEvent } from "../api/library";

let emitMetadata = () => {};
let emitScan: (event: ScanEvent) => void = () => {};

vi.mock("../api/player", () => ({
  playerVideos: vi.fn(() =>
    Promise.resolve({ dirs: ["/apps/videos"], files: ["/apps/videos/Sintel.mkv"] }),
  ),
}));

vi.mock("../api/library", () => ({
  onLibraryMetadata: vi.fn((handler: () => void) => {
    emitMetadata = handler;
    return Promise.resolve(() => {});
  }),
  libraryPoster: vi.fn(() => Promise.resolve(new ArrayBuffer(4))),
  onLibraryScan: vi.fn((handler: (event: ScanEvent) => void) => {
    emitScan = handler;
    return Promise.resolve(() => {});
  }),
  libraryMedia: vi.fn(() =>
    Promise.resolve([
      { id: 1, sourceId: 1, path: "/media/Films/Big Buck Bunny.mp4", kind: "video", title: "Big Buck Bunny", sizeBytes: 1 },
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

  it("replaces a filename with cached metadata after recognition", async () => {
    const file = {
      id: 8, sourceId: 1, path: "/media/Films/Arrival (2016).mkv", kind: "video" as const,
      sizeBytes: 123, title: "Arrival (2016).mkv", year: null, summary: null,
      ageRating: null, certification: null, certificationRegion: null, posterPath: null,
    };
    Object.defineProperty(URL, "createObjectURL", { configurable: true, value: vi.fn(() => "blob:local-poster") });
    Object.defineProperty(URL, "revokeObjectURL", { configurable: true, value: vi.fn() });
    vi.mocked(library.libraryMedia).mockResolvedValueOnce([file]);
    const { unmount } = render(<VideoList onPlay={() => {}} />);
    await screen.findByText(file.title);
    vi.mocked(library.libraryMedia).mockResolvedValueOnce([{
      ...file, title: "Arrival", year: 2016, summary: "A linguist makes first contact.",
      ageRating: 12, certification: "PG-13", certificationRegion: "US", posterPath: "/app/posters/arrival.jpg",
    }]);
    await act(async () => { await emitMetadata(); });
    expect(await screen.findByRole("button", { name: "Arrival (2016)" })).toBeInTheDocument();
    expect(screen.getByText("A linguist makes first contact.")).toBeInTheDocument();
    expect(screen.getByText(/12\+.*US PG-13/)).toBeInTheDocument();
    expect(screen.getByText("This product uses the TMDB API but is not endorsed or certified by TMDB.")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("Library metadata refreshed.");
    expect(library.libraryPoster).toHaveBeenCalledWith("/app/posters/arrival.jpg");
    expect(await screen.findByAltText("")).toHaveAttribute("src", "blob:local-poster");
    unmount();
    expect(URL.revokeObjectURL).toHaveBeenCalledWith("blob:local-poster");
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
