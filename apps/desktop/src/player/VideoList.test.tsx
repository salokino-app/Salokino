import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { playerVideos, type VideoLibrary } from "../api/player";
import { VideoList } from "./VideoList";

vi.mock("../api/player", () => ({
  playerVideos: vi.fn(() =>
    Promise.resolve({
      dirs: ["/apps/videos"],
      files: ["/apps/videos/Sintel.mkv"],
    })
  ),
}));

describe("VideoList", () => {
  it("starts playback of the chosen video", async () => {
    const onPlay = vi.fn();
    render(<VideoList onPlay={onPlay} query="" onQueryChange={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "Sintel" }));
    expect(onPlay).toHaveBeenCalledWith("/apps/videos/Sintel.mkv", "Sintel");
  });

  it("names the first video as the default focus and reserves its bold width", async () => {
    render(<VideoList onPlay={vi.fn()} query="" onQueryChange={vi.fn()} />);
    const button = await screen.findByRole("button", { name: "Sintel" });
    expect(button).toHaveAttribute("data-nav-default");
    expect(button).toHaveAttribute("data-label", "Sintel");
  });

  it("keeps the result of the latest refresh when an older one finishes last", async () => {
    const pending: ((videos: VideoLibrary) => void)[] = [];
    const later = () => new Promise<VideoLibrary>((resolve) => pending.push(resolve));
    vi.mocked(playerVideos).mockImplementationOnce(later).mockImplementationOnce(later);
    render(<VideoList onPlay={vi.fn()} query="" onQueryChange={vi.fn()} />);
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    const [first, second] = pending;
    await act(async () => second({ dirs: ["/v"], files: ["/v/New.mkv"] }));
    await act(async () => first({ dirs: ["/v"], files: ["/v/Old.mkv"] }));
    expect(screen.getByRole("button", { name: "New" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Old" })).toBeNull();
  });
});

it("filters the loaded videos as the search field changes", async () => {
  function Host() {
    const [query, setQuery] = useState("");
    return <VideoList onPlay={vi.fn()} query={query} onQueryChange={setQuery} />;
  }
  render(<Host />);
  const title = await screen.findByRole("button", { name: "Sintel" });
  const field = screen.getByRole("searchbox", { name: "Search videos" });
  fireEvent.change(field, { target: { value: "missing" } });
  expect(title).not.toBeInTheDocument();
  fireEvent.change(field, { target: { value: "INT" } });
  expect(screen.getByRole("button", { name: "Sintel" })).toBeVisible();
});
