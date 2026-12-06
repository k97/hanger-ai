import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UsageProgress } from "../types/usage";

/**
 * One of the usage read commands, kept current: asked on mount, when `args` (compared as JSON) or `scannedAt`
 * change, when the window takes focus and on `usage-changed`. `args === null` asks nothing. A rejected or empty
 * reply is `null`. A reply is only ever handed out under the arguments it answered.
 */
export function useUsageQuery<T>(command: string, args: Record<string, unknown> | null, scannedAt?: unknown): T | null {
  const key = args === null ? null : JSON.stringify([command, args]);
  const [reply, setReply] = useState<{ key: string; value: T | null } | null>(null);

  useEffect(() => {
    if (key === null) return;
    let live = true;
    let latest = 0;
    const ask = () => {
      const mine = ++latest;
      const settle = (value: T | null) => {
        if (live && mine === latest) setReply({ key, value });
      };
      // Async wrappers: outside a Tauri webview (and under a bare mock) these can throw or answer no promise.
      (async () => invoke<T>(...(JSON.parse(key) as [string, Record<string, unknown>])))().then(
        (value) => settle(value ?? null),
        () => settle(null)
      );
    };
    ask();
    window.addEventListener("focus", ask);
    const listening = (async () => listen("usage-changed", ask))();
    listening.catch(() => {});
    return () => {
      live = false;
      window.removeEventListener("focus", ask);
      listening.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [key, scannedAt]);

  return reply !== null && reply.key === key ? reply.value : null;
}

/** How far a long read of the session files has got: asked once, then followed by `usage-progress`. `null` until a
 *  reply, and for a rejected or empty one. */
export function useUsageProgress(): UsageProgress | null {
  const [progress, setProgress] = useState<UsageProgress | null>(null);

  useEffect(() => {
    let live = true;
    let heard = false;
    // Async wrappers, as above.
    const listening = (async () =>
      listen<UsageProgress>("usage-progress", (event) => {
        heard = true;
        if (event.payload) setProgress(event.payload);
      }))();
    // Asked once the listener is up (or cannot be), so a read cannot end between the two unheard.
    const ask = () =>
      (async () => invoke<UsageProgress>("get_usage_progress"))().then(
        // An event that got here first is newer than this answer.
        (reply) => {
          if (live && !heard) setProgress(reply ?? null);
        },
        () => {}
      );
    listening.then(ask, ask);
    return () => {
      live = false;
      listening.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  return progress;
}
