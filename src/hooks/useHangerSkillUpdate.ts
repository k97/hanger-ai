import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useSkillSources } from "./useSkillSources";
import { hangerSourceOf } from "../utils/hangerSkillOf";
import { updateOutcomeLine, updateRefusalLine } from "../utils/updateCopy";
import type { SkillSourceRow, SkillUpdateOutcome } from "../types/skillSources";

export interface HangerSkillUpdateApi {
  /** The install record of the selected skill, or `null`: nothing is offered. */
  source: SkillSourceRow | null;
  /** A check is running. */
  pending: boolean;
  /** What the last press said, for the selected skill; `null` before one and after another skill is selected. */
  line: string | null;
  update(): Promise<void>;
}

/**
 * The one place `propose_skill_update` (docs/ipc.md entry 73) is called from the webview. A press asks the backend to check
 * the repository and, when there is something newer, to file an Update the person approves in the band; the answer is a line.
 * Nothing here changes the store.
 */
export function useHangerSkillUpdate(path: string | undefined, scannedAt: Date | number | null): HangerSkillUpdateApi {
  const source = hangerSourceOf(path, useSkillSources(scannedAt));
  const [pending, setPending] = useState(false);
  const [line, setLine] = useState<string | null>(null);
  const running = useRef(false);
  const name = source?.name ?? null;
  const repo = source?.repo ?? "";

  // Another skill (or none) is selected: its predecessor's answer does not carry over.
  useEffect(() => setLine(null), [name]);

  const update = useCallback(async () => {
    if (name === null || running.current) return;
    running.current = true;
    setPending(true);
    try {
      const outcome = await invoke<SkillUpdateOutcome>("propose_skill_update", { name });
      setLine(updateOutcomeLine(outcome, name));
    } catch (code) {
      setLine(updateRefusalLine(code, name, repo));
    } finally {
      running.current = false;
      setPending(false);
    }
  }, [name, repo]);

  return { source, pending, line, update };
}
