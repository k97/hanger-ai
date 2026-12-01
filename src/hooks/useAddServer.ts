import { useCallback, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SwitchReply } from "../types/engineContext";
import type { AddOutcome, NewServer } from "../types/newServer";
import { codeOf } from "../utils/switchCopy";

/**
 * What the Add server screen's Add button does (docs/plans/2026-12-01-add-server-redesign.md, section 5): one
 * `add_mcp_server` call per ticked engine, in the order given and one at a time, so each row can land as its write
 * does and a slow engine does not hold the others. A refusal never stops the rest and nothing already written is
 * rolled back: each engine has its own receipt. Try again re-sends only an engine that was refused. Undo takes one
 * engine's write back with the receipt it left: it is not a toggle, and nothing offers to put the server back.
 */

/** The engines to write, and what to write, as the screen read them. */
export interface AddRequest {
  engines: { id: string; name: string }[];
  server: NewServer;
  /** The repository's path when the server goes into its own file. */
  project?: string;
  /** The registration key of the server being copied: the backend carries its non-secret literals. */
  copyFrom?: string;
}

/** The commands the hook calls. The default is IPC; a specimen passes stubs. */
export interface AddApi {
  add: (engineId: string, server: NewServer, project?: string, copyFrom?: string) => Promise<SwitchReply>;
  undo: (engineId: string, receiptId: string, project?: string) => Promise<SwitchReply>;
}

const liveApi: AddApi = {
  add: (engineId, server, project, copyFrom) =>
    invoke<SwitchReply>("add_mcp_server", {
      engineId,
      server,
      ...(project !== undefined && { project }),
      ...(copyFrom !== undefined && { copyFrom }),
    }),
  undo: (engineId, receiptId, project) =>
    invoke<SwitchReply>("undo_mcp_switch", { engineId, receiptId, ...(project !== undefined && { project }) }),
};

async function write(api: AddApi, engine: { id: string; name: string }, req: AddRequest): Promise<AddOutcome> {
  try {
    const reply = await api.add(engine.id, req.server, req.project, req.copyFrom);
    return { status: "added", engineId: engine.id, engineName: engine.name, reply };
  } catch (e) {
    // The backend rejects with a code and nothing else; anything that is not one reads as no code.
    return { status: "refused", engineId: engine.id, engineName: engine.name, code: codeOf(e) };
  }
}

export function useAddServer(api: AddApi = liveApi) {
  const [outcomes, setOutcomes] = useState<AddOutcome[]>([]);
  const [request, setRequest] = useState<AddRequest | null>(null);
  const [adding, setAdding] = useState(false);
  // A ref, not the state: two presses in one frame both see the state as idle.
  const busy = useRef(false);
  const requestRef = useRef<AddRequest | null>(null);
  const outcomesRef = useRef<AddOutcome[]>([]);
  // Engines taken back, engines being taken back now, and why an Undo was refused: by engine id.
  const [removed, setRemoved] = useState<ReadonlySet<string>>(new Set());
  const [undoing, setUndoing] = useState<ReadonlySet<string>>(new Set());
  const [undoRefused, setUndoRefused] = useState<Record<string, string>>({});
  const removedRef = useRef(new Set<string>());
  const undoingRef = useRef(new Set<string>());

  const forgetUndos = () => {
    removedRef.current = new Set();
    setRemoved(removedRef.current);
    setUndoRefused({});
  };

  const publish = (next: AddOutcome[]) => {
    outcomesRef.current = next;
    setOutcomes(next);
  };

  /** Resolves to the outcomes, or `null` when a write was already in flight and nothing was sent. */
  const add = useCallback(
    async (req: AddRequest): Promise<AddOutcome[] | null> => {
      if (busy.current) return null;
      busy.current = true;
      setAdding(true);
      requestRef.current = req;
      setRequest(req);
      forgetUndos();
      publish([]);
      try {
        const done: AddOutcome[] = [];
        for (const engine of req.engines) {
          done.push(await write(api, engine, req));
          publish([...done]);
        }
        return done;
      } finally {
        busy.current = false;
        setAdding(false);
      }
    },
    [api],
  );

  /** Re-sends one refused engine. `null` when nothing was sent: it was added, or unknown, or a write is in flight. */
  const retry = useCallback(
    async (engineId: string): Promise<AddOutcome[] | null> => {
      const req = requestRef.current;
      const engine = req?.engines.find((e) => e.id === engineId);
      const was = outcomesRef.current.find((o) => o.engineId === engineId);
      if (busy.current || !req || !engine || was?.status !== "refused") return null;
      busy.current = true;
      setAdding(true);
      try {
        const again = await write(api, engine, req);
        const next = outcomesRef.current.map((o) => (o.engineId === engineId ? again : o));
        publish(next);
        return next;
      } finally {
        busy.current = false;
        setAdding(false);
      }
    },
    [api],
  );

  /** Takes one added engine back. `true` when it was; `false` when nothing changed, with the reason in `undoRefused` if the engine refused. */
  const undo = useCallback(
    async (engineId: string): Promise<boolean> => {
      const o = outcomesRef.current.find((x) => x.engineId === engineId);
      if (o?.status !== "added" || o.reply.receipt_id === null || !o.reply.undoable) return false;
      if (removedRef.current.has(engineId) || undoingRef.current.has(engineId)) return false;
      undoingRef.current = new Set(undoingRef.current).add(engineId);
      setUndoing(undoingRef.current);
      setUndoRefused(({ [engineId]: _, ...rest }) => rest);
      try {
        await api.undo(engineId, o.reply.receipt_id, requestRef.current?.project);
        removedRef.current = new Set(removedRef.current).add(engineId);
        setRemoved(removedRef.current);
        return true;
      } catch (e) {
        setUndoRefused((m) => ({ ...m, [engineId]: codeOf(e) }));
        return false;
      } finally {
        undoingRef.current = new Set([...undoingRef.current].filter((id) => id !== engineId));
        setUndoing(undoingRef.current);
      }
    },
    [api],
  );

  const reset = useCallback(() => {
    requestRef.current = null;
    setRequest(null);
    forgetUndos();
    publish([]);
  }, []);

  return { outcomes, adding, request, removed, undoing, undoRefused, add, retry, undo, reset };
}
