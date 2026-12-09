import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { libraryBrowse, type BrowseItem } from "./api/browse";
import { forgetFocus } from "./nav/focus";

vi.mock("./api/browse", () => ({
  libraryBrowse: vi.fn(),
  onRecognition: vi.fn(async () => () => {}),
  cachedPoster: vi.fn(),
}));
vi.mock("./api/library", () => ({
  librarySources: vi.fn(async () => []),
  onLibraryScan: vi.fn(async () => () => {}),
}));
vi.mock("./api/app", () => ({ getAppInfo: vi.fn(async () => ({ name: "Salokino" })) }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => {}) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("./player/PlayerScreen", () => ({
  PlayerScreen: ({ path, startAt, onBack }: { path: string; startAt: number; onBack: (p: number, d: number) => void }) =>
    <button onClick={() => onBack(20, 100)}>Playing {path} at {startAt}</button>,
}));

const film: BrowseItem = {
  id: 1, title: "Arrival", source: "Disk", sourceId: 1, path: "/disk/movie.mkv",
  year: 2016, genres: ["Drama"], summary: "First contact.", posterPath: null,
  seriesId: null, series: null, seriesSummary: null, season: null, episode: null,
};
const episodes = [1,2].map(n => ({
  ...film, id: n + 1, path: "/disk/episode-" + n, title: "Atlas S0" + n + "E01",
  series: "Atlas", seriesId: "tv/5", seriesSummary: "An expedition.", season: n, episode: 1,
}));
const catalog = [film, ...episodes];

beforeEach(() => {
  forgetFocus();
  localStorage.clear();
  vi.clearAllMocks();
  vi.mocked(libraryBrowse).mockImplementation(async query => catalog.filter(item =>
    item.title.toLowerCase().includes(query.text?.toLowerCase() ?? "") &&
    (!query.genre || item.genres.includes(query.genre)) && (!query.year || query.year === item.year)));
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  HTMLDialogElement.prototype.close = function () { this.removeAttribute("open"); };
});

function activate(button: HTMLElement) {
  act(() => button.focus());
  fireEvent.click(button); // Native buttons dispatch click on Enter.
}
function back() { fireEvent.keyDown(document.activeElement ?? window, { key: "Escape" }); }
const button = (name: string) => screen.getByRole("button", { name });

it("opens Sources from an empty Home and restores the opener on Back", async () => {
  vi.mocked(libraryBrowse).mockResolvedValue([]);
  render(<App />);
  expect(await screen.findByRole("heading", { name: "Your library is empty" })).toBeVisible();
  activate(button("Settings"));
  expect(screen.getByRole("heading", { name: "Sources" })).toHaveFocus();
  back();
  expect(button("Settings")).toHaveFocus();
});

it("keeps the filtered grid, play button and library selection on return, and resumes from Home", async () => {
  render(<App />);
  activate(button("Films"));
  await screen.findByRole("region", { name: "Films" });
  activate(button("Genre: All"));
  activate(within(screen.getByRole("dialog", { name: "Genre" })).getByRole("button", { name: "Drama" }));
  const tile = await screen.findByRole("button", { name: "Arrival" });
  expect(libraryBrowse).toHaveBeenCalledWith(expect.objectContaining({ genre: "Drama" }));
  activate(tile);
  activate(button("Play"));
  activate(button("Playing /disk/movie.mkv at 0"));
  expect(button("Play")).toHaveFocus();
  back();
  expect(button("Arrival")).toHaveFocus();
  back();
  expect(button("Sort: Recently added")).toHaveFocus();
  activate(button("Home"));
  const shelf = screen.getByRole("region", { name: "Continue watching" });
  activate(within(shelf).getByRole("button", { name: "Arrival" }));
  activate(button("Playing /disk/movie.mkv at 20"));
  expect(within(screen.getByRole("region", { name: "Continue watching" })).getByRole("button")).toHaveFocus();
});

it("searches on the TV keyboard and restores the selected season, episode and search result", async () => {
  render(<App />);
  activate(button("Search"));
  const field = screen.getByRole("searchbox");
  expect(field).toHaveFocus();
  expect(screen.getByText("Press Enter to type")).toBeVisible();
  fireEvent.keyDown(field, { key: "Enter" });
  activate(button("a"));
  activate(button("t"));
  expect(field).toHaveValue("at");
  const tile = await screen.findByRole("button", { name: "Atlas" });
  act(() => button("j").focus());
  fireEvent.keyDown(document.activeElement!, { key: "ArrowRight" });
  expect(tile).toHaveFocus();
  activate(tile);
  activate(button("Season 2"));
  expect(button("Atlas S02E01 First contact.")).toHaveFocus();
  activate(button("Atlas S02E01 First contact."));
  activate(button("Playing /disk/episode-2 at 0"));
  expect(button("Atlas S02E01 First contact.")).toHaveFocus();
  back();
  expect(button("Season 2")).toHaveFocus();
  back();
  expect(button("Play episode 1")).toHaveFocus();
  back();
  expect(button("Atlas")).toHaveFocus();
  expect(screen.getByRole("searchbox")).toHaveValue("at");
});
