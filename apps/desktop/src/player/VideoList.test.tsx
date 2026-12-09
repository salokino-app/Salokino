import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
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
});
