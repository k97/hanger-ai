import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SkillSourceRow } from "../types/skillSources";

/**
 * The skills Hanger installed itself (`get_skill_sources`, docs/ipc.md entry 70), read again
 * whenever a scan lands. `null` until the answer arrives and when it fails: a caller that draws
 * something only for a skill Hanger did not install (gh's one-click Update) draws nothing while
 * `null`, so a slow or failed read never shows the button on a skill it might exclude.
 */
export function useSkillSources(scannedAt: Date | number | null): SkillSourceRow[] | null {
  const [sources, setSources] = useState<SkillSourceRow[] | null>(null);
  useEffect(() => {
    let cancelled = false;
    // Unknown while the read is in flight: the old list may lack a skill installed since the last scan.
    setSources((held) => (held === null ? held : null));
    invoke<SkillSourceRow[]>("get_skill_sources")
      .then((rows) => {
        if (!cancelled) setSources(Array.isArray(rows) ? rows : null);
      })
      .catch(() => {
        if (!cancelled) setSources(null);
      });
    return () => {
      cancelled = true;
    };
  }, [scannedAt]);
  return sources;
}
