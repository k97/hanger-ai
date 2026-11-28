import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { EngineContext } from "../types/engineContext";

/**
 * One repository's engine contexts: `get_engine_contexts` with the
 * repository's root, byte for byte, as `project` (Task 9 of
 * docs/plans/2026-11-28-slice2-per-project-plan.md). `null` until the first
 * read lands; a read that fails keeps what was there.
 *
 * Read again when the root or `refreshKey` moves (RepoPane passes the last
 * scan's time, so a rescan, or a measure made elsewhere followed by one,
 * reads fresh contexts). A switch's or an Undo's reply goes to `record`,
 * which replaces that engine's entry. Measuring is never offered here:
 * `measure_engine_context` replies with a machine context, which must not
 * replace a project one.
 */
export function useProjectContexts(
  repoPath: string,
  refreshKey?: unknown
): { contexts: EngineContext[] | null; record: (ctx: EngineContext | null) => void } {
  const [contexts, setContexts] = useState<EngineContext[] | null>(null);

  useEffect(() => {
    let stale = false;
    invoke<EngineContext[]>("get_engine_contexts", { project: repoPath })
      .then((reply) => {
        if (!stale && Array.isArray(reply)) setContexts(reply);
      })
      .catch(() => {
        // The contexts stay as they were.
      });
    return () => {
      stale = true;
    };
  }, [repoPath, refreshKey]);

  const record = useCallback((ctx: EngineContext | null) => {
    if (!ctx) return;
    setContexts((prev) => prev?.map((c) => (c.engine_id === ctx.engine_id ? ctx : c)) ?? prev);
  }, []);

  return { contexts, record };
}
