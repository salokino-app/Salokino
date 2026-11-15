import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type PlayerState =
  | { name: "pause"; value: boolean }
  | { name: "time-pos"; value: number }
  | { name: "duration"; value: number }
  | { name: "filename"; value: string }
  | { name: "idle"; value: boolean };

/** Runs an mpv command through the `player_command` Tauri command. */
export function playerCommand(name: string, args: string[] = []): Promise<void> {
  return invoke("player_command", { name, args });
}

/** Returns the current playback state, to fill in events missed before listening. */
export function playerSnapshot(): Promise<PlayerState[]> {
  return invoke<PlayerState[]>("player_snapshot");
}

/** Lists the spike fixtures found on disk. */
export function playerFixtures(): Promise<string[]> {
  return invoke<string[]>("player_fixtures");
}

/** Subscribes to playback property changes emitted by Rust. */
export function onPlayerState(handler: (state: PlayerState) => void): Promise<UnlistenFn> {
  return listen<PlayerState>("player-state", (event) => handler(event.payload));
}
