import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { NewServer, NewServerCheck } from "../types/newServer";
import { codeOf } from "../utils/switchCopy";

/**
 * The verdict behind the engine rows (docs/plans/2026-12-01-add-server-redesign.md, 4.2 and A3): `check_new_server`
 * for the entry as it stands. The first entry is asked about at once; an edit waits for a pause, so typing in a field
 * asks once; the earlier answer is kept as stale while a new one is in flight; five seconds with no answer is its
 * own state; and a window that regains focus asks again, so trusting a folder in an engine and coming back works.
 */

export const CHECK_DEBOUNCE_MS = 300;
export const CHECK_TIMEOUT_MS = 5_000;

export interface CheckApi {
  check: (server: NewServer, project?: string, copyFrom?: string) => Promise<NewServerCheck>;
}

const liveApi: CheckApi = {
  check: (server, project, copyFrom) =>
    invoke<NewServerCheck>("check_new_server", {
      server,
      ...(project !== undefined && { project }),
      ...(copyFrom !== undefined && { copyFrom }),
    }),
};

/**
 * `idle`: nothing to ask about. `checking`: a question is waiting or in flight, and `check` is the last answer, if
 * any, which no longer fits the entry. `ready`: `check` answers the entry as it is. `timeout`: no answer in
 * five seconds; a late one still lands. `failed`: the call was refused, with the backend's `code` (or none).
 */
export type CheckStatus = "idle" | "checking" | "ready" | "timeout" | "failed";

interface State {
  status: CheckStatus;
  check: NewServerCheck | null;
  code: string;
}

export function useNewServerCheck(server: NewServer | null, scope: { project?: string; copyFrom?: string }, api: CheckApi = liveApi) {
  const key = server === null ? null : JSON.stringify([server, scope.project ?? null, scope.copyFrom ?? null]);
  const [state, setState] = useState<State>({ status: key === null ? "idle" : "checking", check: null, code: "" });
  const [nonce, setNonce] = useState(0);
  // The callers build their api inline; the effect must not restart on a new object each render.
  const apiRef = useRef(api);
  apiRef.current = api;
  const latest = useRef({ server, scope });
  latest.current = { server, scope };
  // Whether an earlier entry has been asked about, and whether the next ask is a focus: neither waits.
  const asked = useRef(false);
  const atOnce = useRef(false);

  useEffect(() => {
    if (key === null) {
      asked.current = false;
      setState({ status: "idle", check: null, code: "" });
      return;
    }
    const onFocus = () => {
      atOnce.current = true;
      setNonce((n) => n + 1);
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [key]);

  useEffect(() => {
    const now = latest.current;
    if (key === null || now.server === null) return;
    let live = true;
    setState((s) => ({ ...s, status: "checking" }));
    const wait = asked.current && !atOnce.current ? CHECK_DEBOUNCE_MS : 0;
    asked.current = true;
    atOnce.current = false;
    let slow: ReturnType<typeof setTimeout> | undefined;
    const start = setTimeout(() => {
      slow = setTimeout(() => live && setState((s) => ({ ...s, status: "timeout" })), CHECK_TIMEOUT_MS);
      apiRef.current
        .check(now.server!, now.scope.project, now.scope.copyFrom)
        .then((check) => live && setState({ status: "ready", check, code: "" }))
        .catch((e) => live && setState({ status: "failed", check: null, code: codeOf(e) }))
        .finally(() => clearTimeout(slow));
    }, wait);
    return () => {
      live = false;
      clearTimeout(start);
      clearTimeout(slow);
    };
  }, [key, nonce]);

  return state;
}
