import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * A polite live region. Each message is inserted as a new element instead of
 * changing the text in place: WebKitGTK reports added elements to screen
 * readers, but not text changes (#43).
 *
 * Orca still ignores the region, so each message is also spoken through the
 * `announce` command (speech-dispatcher, Linux only).
 */
export function Announcer({
  message,
  id,
  role = "status",
  className = "visually-hidden",
}: {
  message: string;
  id: number;
  role?: "status" | "alert";
  className?: string;
}) {
  useEffect(() => {
    if (message) invoke("announce", { text: message }).catch(() => {});
  }, [message, id]);

  return (
    <div role={role} className={className}>
      {message && <div key={id}>{message}</div>}
    </div>
  );
}
