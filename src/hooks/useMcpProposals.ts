import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { PendingProposals } from "../types/mcpProposals";

/** How often the app asks for waiting proposals while the window is visible. */
export const POLL_MS = 3000;

/**
 * The proposals engines have filed through Hanger's MCP server and nobody has
 * decided yet (`list_mcp_proposals`, docs/ipc.md entry 25). Asked on mount,
 * every `POLL_MS` while the document is visible, and once more whenever the
 * window gains focus; no event, so nothing in the backend pushes. `null`
 * until the first answer. `refresh` asks at once, after a decision.
 */
export function useMcpProposals(): { pending: PendingProposals | null; refresh: () => void } {
  const [pending, setPending] = useState<PendingProposals | null>(null);
  // Only the latest request may land: a poll that started before a decision
  // must not put the decided proposal back.
  const seq = useRef(0);
  const live = useRef(true);

  const refresh = useCallback(() => {
    const mine = ++seq.current;
    invoke<PendingProposals>("list_mcp_proposals")
      .then((reply) => {
        if (live.current && seq.current === mine) setPending(reply ?? null);
      })
      // The command does not fail; a rejection keeps what was there.
      .catch(() => {});
  }, []);

  useEffect(() => {
    live.current = true;
    const poll = () => {
      if (document.visibilityState === "visible") refresh();
    };
    poll();
    const timer = setInterval(poll, POLL_MS);
    window.addEventListener("focus", refresh);
    return () => {
      live.current = false;
      clearInterval(timer);
      window.removeEventListener("focus", refresh);
    };
  }, [refresh]);

  return { pending, refresh };
}
