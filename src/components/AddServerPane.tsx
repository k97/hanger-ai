import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AddServerForm, { type AddEngine, type AddRepository, type AddServerApi } from "./AddServerForm";
import RegistrySearch, { type RegistryApi } from "./RegistrySearch";
import { captionClass } from "./typeRoles";
import type { SwitchReply } from "../types/engineContext";
import type { EntryFill, NewServer } from "../types/newServer";
import { copyPreviewLine, copyValuesLine, failureLine } from "../utils/switchCopy";

/**
 * The inspector column's body for "Add server" and "Copy to…"
 * (docs/plans/2026-11-28-card-layout-round.md, P3 addendum, option A): the
 * MCP Registry search on top and the form below it. A copy has no search: it
 * reads the server's entry (`get_mcp_server_entry`, references only, never a
 * value) into the same form and the user submits it through `add_mcp_server`, which also carries the
 * source's non-secret literal values (`copy_from`) so a copy equals a model's.
 * The cap above carries the one head, so the form draws none.
 */
export interface AddServerPaneProps {
  engines: AddEngine[];
  /** Set when opened from a repository's view: the form offers "Save in". Not for a copy. */
  repository?: AddRepository;
  /** Copy this declared server (a registration key) instead of adding by hand. */
  copyFrom?: { key: string; name: string };
  onAdded: (reply: SwitchReply, engine: AddEngine, server: NewServer, project?: string) => void;
  onCancel: () => void;
  api?: AddServerApi;
  registryApi?: RegistryApi;
  /** `get_mcp_add_targets` failed: the form says so over an empty "Add to" list. */
  enginesUnreadable?: boolean;
}

export default function AddServerPane({ engines, repository, copyFrom, onAdded, onCancel, api, registryApi, enginesUnreadable }: AddServerPaneProps) {
  // A Registry entry fills the form; a new fill remounts it so its fields start from the entry.
  const [filled, setFilled] = useState<{ server: NewServer; nonce: number } | null>(null);
  const [copied, setCopied] = useState<EntryFill | null>(null);
  const [readFailure, setReadFailure] = useState<string | null>(null);

  useEffect(() => {
    if (!copyFrom) return;
    let stale = false;
    setCopied(null);
    setReadFailure(null);
    invoke<EntryFill>("get_mcp_server_entry", { fromKey: copyFrom.key })
      .then((entry) => !stale && setCopied(entry))
      .catch((e) => !stale && setReadFailure(failureLine(typeof e === "string" ? e : "", { engine: "", server: copyFrom.name })));
    return () => {
      stale = true;
    };
  }, [copyFrom?.key]);

  // pb-20: the dev-only annotation toolbar floats over the bottom right; the last line must scroll clear of it.
  if (copyFrom) {
    return (
      <div className="flex flex-col gap-4 px-[18px] pt-4 pb-20">
        {readFailure && (
          <p role="alert" className="text-small text-state-danger leading-caption">
            {readFailure}
          </p>
        )}
        {copied && (
          <AddServerForm
            key={copyFrom.key}
            engines={engines}
            enginesUnreadable={enginesUnreadable}
            initial={copied.server}
            copyFrom={copyFrom.key}
            submitLabel="Copy"
            preview={(engine) =>
              engine ? (
                <>
                  <p className={captionClass}>{copyPreviewLine({ server: copyFrom.name, engine: engine.name })}</p>
                  {copied.literal_keys.length > 0 && <p className={captionClass}>{copyValuesLine(copied.literal_keys)}</p>}
                </>
              ) : null
            }
            onAdded={onAdded}
            onCancel={onCancel}
            api={api}
          />
        )}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-5 px-[18px] pt-4 pb-20">
      <RegistrySearch onFill={(server) => setFilled({ server, nonce: (filled?.nonce ?? 0) + 1 })} api={registryApi} />
      <AddServerForm
        key={filled?.nonce ?? 0}
        engines={engines}
        enginesUnreadable={enginesUnreadable}
        repository={repository}
        initial={filled?.server}
        onAdded={onAdded}
        onCancel={onCancel}
        api={api}
      />
    </div>
  );
}
