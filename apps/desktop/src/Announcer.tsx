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
  return (
    <div role={role} className={className}>
      {message && <Message key={id} message={message} />}
    </div>
  );
}

/** One announcement. A new `key` mounts it again, so a repeated text is spoken again. */
function Message({ message }: { message: string }) {
  useEffect(() => {
    invoke("announce", { text: message }).catch(() => {});
  }, [message]);

  return <div>{message}</div>;
}
