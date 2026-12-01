import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddServerScreen, { type AddScreenApi } from "./AddServerScreen";
import type { RegistryApi } from "./RegistrySearch";
import type { EntryGroup } from "../hooks/useMcpSwitch";
import type { AddEngine, EntryFill } from "../types/newServer";
import { copySourceLine } from "../utils/addScreenCopy";
import { codeOf } from "../utils/switchCopy";

/**
 * The inspector column's body for "Add server" and "Copy to…" (docs/plans/2026-12-01-add-server-redesign.md, A3):
 * the paste screen, or, for a copy, the screen over the server's entry. A copy has no paste box: the pane reads the
 * entry (`get_mcp_server_entry`, references only, never a value) and hands it to the screen, which sends the
 * registration key with the judge's question and with each write so a copy carries the source's non-secret
 * literals. The cap above carries the one head, so the screen draws none.
 */
export interface AddServerPaneProps {
  engines: AddEngine[];
  /** Set when opened from a repository's view: the screen offers "Save in" and starts on the repository. Not for a copy. */
  repository?: { path: string };
  /** Copy this declared server (a registration key) instead of adding by hand. */
  copyFrom?: { key: string; name: string };
  onAdded: (group: EntryGroup) => void;
  /** A file changed without the pane closing: a partial add, or one engine taken back. */
  onChanged?: () => void;
  onCancel: () => void;
  api?: AddScreenApi;
  registryApi?: RegistryApi;
  /** `get_mcp_add_targets` failed: the screen says so over an empty "Add to" list. */
  enginesUnreadable?: boolean;
}

export default function AddServerPane({ engines, repository, copyFrom, onAdded, onChanged, onCancel, api, registryApi, enginesUnreadable }: AddServerPaneProps) {
  const [entry, setEntry] = useState<EntryFill | null>(null);
  const [readFailure, setReadFailure] = useState<string | null>(null);

  useEffect(() => {
    if (!copyFrom) return;
    let stale = false;
    setEntry(null);
    setReadFailure(null);
    invoke<EntryFill>("get_mcp_server_entry", { fromKey: copyFrom.key })
      .then((read) => !stale && setEntry(read))
      .catch((e) => !stale && setReadFailure(copySourceLine(codeOf(e))));
    return () => {
      stale = true;
    };
  }, [copyFrom?.key]);

  // pb-20: the dev-only annotation toolbar floats over the bottom right; the last line must scroll clear of it.
  return (
    <div className="flex flex-col gap-4 px-[18px] pt-4 pb-20">
      {readFailure && (
        <p role="alert" className="text-small text-state-danger leading-caption">
          {readFailure}
        </p>
      )}
      {(!copyFrom || entry) && (
        <AddServerScreen
          key={copyFrom?.key ?? "add"}
          engines={engines}
          enginesUnreadable={enginesUnreadable}
          repository={copyFrom ? undefined : repository}
          copy={copyFrom && entry ? { key: copyFrom.key, name: copyFrom.name, entry } : undefined}
          onAdded={onAdded}
          onChanged={onChanged}
          onCancel={onCancel}
          api={api}
          registryApi={registryApi}
        />
      )}
    </div>
  );
}
