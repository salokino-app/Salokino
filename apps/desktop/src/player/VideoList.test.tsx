import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { playerVideos, type VideoLibrary } from "../api/player";
import { VideoList } from "./VideoList";

vi.mock("../api/player", () => ({
  playerVideos: vi.fn(() =>
    Promise.resolve({ dirs: ["/apps/videos"], files: ["/apps/videos/Sintel.mkv"] }),
  ),
}));

describe("VideoList", () => {
  it("starts playback of the chosen video", async () => {
    const onPlay = vi.fn();
    render(<VideoList onPlay={onPlay} />);
    fireEvent.click(await screen.findByRole("button", { name: "Sintel" }));
    expect(onPlay).toHaveBeenCalledWith("/apps/videos/Sintel.mkv", "Sintel");
  });

  it("names the first video as the default focus and reserves its bold width", async () => {
    render(<VideoList onPlay={vi.fn()} />);
    const button = await screen.findByRole("button", { name: "Sintel" });
    expect(button).toHaveAttribute("data-nav-default");
    expect(button).toHaveAttribute("data-label", "Sintel");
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
