import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface AppInfo {
  name: string;
  version: string;
}

/** Calls the `get_app_info` Tauri command. */
export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("get_app_info");
}

/** Subscribes to the `uptime` event emitted by Rust every second. */
export function onUptime(handler: (seconds: number) => void): Promise<UnlistenFn> {
  return listen<number>("uptime", (event) => handler(event.payload));
}
