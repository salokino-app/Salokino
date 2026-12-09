interface Entry {
  path: string;
  position: number;
  finished: boolean;
}

export function readHistory(): Entry[] {
  try {
    const data: unknown = JSON.parse(localStorage.getItem("salokino.playback") ?? "[]");
    return Array.isArray(data) ? data.filter(e => e && typeof e.path === "string" &&
      Number.isFinite(e.position) && typeof e.finished === "boolean") : [];
  } catch {
    return [];
  }
}

export function recordProgress(history: Entry[], path: string, position: number, duration: number) {
  if (position <= 0 || !Number.isFinite(position)) return history;
  const entry = { path, position, finished: duration > 0 && position >= duration - 1 };
  const next = [entry, ...history.filter(e => e.path !== path)];
  try { localStorage.setItem("salokino.playback", JSON.stringify(next)); } catch { /* Session history still works. */ }
  return next;
}
