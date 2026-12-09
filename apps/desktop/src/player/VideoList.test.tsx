import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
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
