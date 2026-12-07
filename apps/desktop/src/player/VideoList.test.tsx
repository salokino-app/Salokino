import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { VideoList } from "./VideoList";

vi.mock("../api/player", () => ({
  playerVideos: vi.fn(() =>
    Promise.resolve({ dirs: ["/apps/videos"], files: ["/apps/videos/Sintel.mkv"] }),
  ),
}));

vi.mock("../api/library", () => ({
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
});
