import { useEffect, useId, useMemo, useRef, useState } from "react";
import EngineTickRows, { SaveIn, tickedIds } from "./EngineTickRows";
import PasteBox from "./PasteBox";
import ResultRows from "./ResultRows";
import ReadBackCard from "./ReadBackCard";
import { miniBtnClass, miniBtnFillClass } from "./miniButton";
import type { RegistryApi } from "./RegistrySearch";
import { captionClass, sectionHeadClass } from "./typeRoles";
import type { EntryGroup } from "../hooks/useMcpSwitch";
import { useAddServer, type AddApi, type AddRequest } from "../hooks/useAddServer";
import { useNewServerCheck, type CheckApi } from "../hooks/useNewServerCheck";
import {
  CHECKING,
  CHECK_TIMEOUT,
  CHOOSE_ENGINE,
  FIX_MARKED,
  COPY,
  NO_ENGINE,
  NO_ENGINE_IN_REPOSITORY,
  SAVE_IN_GLOBAL,
  addsToLine,
  copySourceLine,
  copyingLine,
} from "../utils/addScreenCopy";
import { parsePaste, serialiseServer, type PasteResult } from "../utils/pasteServer";
import { joinNames } from "../utils/prose";
import { addRefusalLine, copyPreviewLine, copyValuesLine } from "../utils/switchCopy";
import type { AddEngine, AddOutcome, EntryFill, NewServer } from "../types/newServer";

/**
 * The Add server screen (docs/plans/2026-12-01-add-server-redesign.md, section 7): a paste box, a card that reads
 * it back, "Save in" and "Add to" with each engine's limit on its row before Add. The draft lives in this
 * component's state and nowhere else: it is never stored, Cancel and unmounting discard it, and the raw paste never
 * leaves it. What crosses IPC is the parsed entry, to the judge and to each engine written.
 */

/** The two commands the screen calls. The default is IPC; a specimen passes stubs. */
export type AddScreenApi = CheckApi & AddApi;

export interface AddServerScreenProps {
  engines: AddEngine[];
  /** `get_mcp_add_targets` failed: an empty list is then Hanger's failure, not a finding. */
  enginesUnreadable?: boolean;
  /** Set when opened from a repository's view: "Save in" appears and starts on the repository. */
  repository?: { path: string };
  /** "Copy to…": the registration key and name of the server being copied, and the entry read from it. There is no paste box. */
  copy?: { key: string; name: string; entry: EntryFill };
  /**
   * Called once when the add is done and the pane should close: every engine written, or Done pressed with some
   * still added. The group is what the notice and its one Undo take over; the caller closes the pane.
   */
  onAdded: (group: EntryGroup) => void;
  /** A file changed (a partial add, or one engine taken back): the lists should be read again. */
  onChanged?: () => void;
  onCancel: () => void;
  api?: AddScreenApi;
  registryApi?: RegistryApi;
}

/** How long typing waits before the text is read. A paste, a chip and Enter read at once. */
const READ_PAUSE_MS = 400;

export default function AddServerScreen({ engines, enginesUnreadable, repository, copy, onAdded, onChanged, onCancel, api, registryApi }: AddServerScreenProps) {
  const [text, setText] = useState("");
  const [read, setRead] = useState<PasteResult | null>(null);
  // The card's entry as the person has edited it; it starts over only when the text read is new.
  const [server, setServer] = useState<NewServer | null>(copy?.entry.server ?? null);
  // A Registry listing wrote the text, not the person: the event says where the server came from.
  const [fromRegistry, setFromRegistry] = useState(false);
  const [scope, setScope] = useState<"global" | "repository">(repository ? "repository" : "global");
  // The engines the person ticked or cleared by hand: `true` or `false`, kept across later verdicts.
  const [touched, setTouched] = useState<Record<string, boolean>>({});
  const [focusName, setFocusName] = useState(false);
  // The pane can be closed while an add is still being written; the add finishes, and what it wrote is announced.
  const captionId = useId();
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const readTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const lastRead = useRef("");
  const nameRef = useRef<HTMLInputElement>(null);

  const inRepository = scope === "repository" && repository !== undefined;
  const project = inRepository ? repository.path : undefined;
  const adder = useAddServer(api);
  // An entry with no name is not asked about: every engine would answer with the name's refusal.
  const judged = server !== null && server.name !== "" ? server : null;
  const verdict = useNewServerCheck(judged, { project, copyFrom: copy?.key }, api);
  const ticked = useMemo(() => tickedIds(engines, verdict.check, touched), [engines, verdict.check, touched]);

  useEffect(() => () => clearTimeout(readTimer.current), []);
  useEffect(() => {
    if (focusName && nameRef.current) {
      nameRef.current.focus();
      setFocusName(false);
    }
  }, [focusName, server]);

  function commit(next: string) {
    clearTimeout(readTimer.current);
    if (next.trim() === "") {
      setRead(null);
      setServer(null);
      lastRead.current = "";
      return null;
    }
    const result = parsePaste(next);
    setRead(result);
    if (!result.ok) setServer(null);
    // The same text read again keeps what the person edited on the card.
    else if (next !== lastRead.current) setServer(result.reading.server);
    lastRead.current = next;
    return result;
  }

  function onText(next: string, how: "type" | "paste" | "now") {
    setFromRegistry(false);
    setText(next);
    if (how === "type") {
      clearTimeout(readTimer.current);
      readTimer.current = setTimeout(() => commit(next), READ_PAUSE_MS);
    } else {
      commit(next);
    }
  }

  const pickedEngines = engines.filter((e) => ticked.has(e.id));
  const check = verdict.check;
  const anyCanTake = check?.engines.some((v) => v.take.kind === "ok") ?? false;
  const fieldsClear = check !== null && check.fields.length === 0;
  // The judge refused the entry itself: every engine answers with that, so it is said under its field, once.
  const entryRefused = check !== null && check.fields.length > 0;
  const canAdd = verdict.status === "ready" && fieldsClear && pickedEngines.length > 0 && !adder.adding && judged !== null;
  const reading = read?.ok ? read.reading : null;

  const groupOf = (outcomes: AddOutcome[], request: AddRequest, gone: ReadonlySet<string>): EntryGroup => ({
    kind: copy ? "copied" : "added",
    source: copy ? "copy" : fromRegistry ? "registry" : (reading?.shape ?? "command"),
    serverName: request.server.name,
    project: request.project,
    // An engine taken back is no longer part of the add.
    outcomes: outcomes.filter((o) => !gone.has(o.engineId)),
  });

  /** Every engine written closes the pane; otherwise the rows stay, and a rescan reads what was written. */
  function settle(outcomes: AddOutcome[] | null, request: AddRequest) {
    if (outcomes === null) return;
    // Closed mid-add: no rows to show and no Undo on them, so the notice and its one Undo are all there is.
    if (!mounted.current) {
      if (outcomes.some((o) => o.status === "added")) onAdded(groupOf(outcomes, request, new Set()));
      return;
    }
    if (outcomes.every((o) => o.status === "added")) onAdded(groupOf(outcomes, request, adder.removed));
    else if (outcomes.some((o) => o.status === "added")) onChanged?.();
  }

  function submit() {
    if (!canAdd || judged === null) return;
    const request = { engines: pickedEngines.map((e) => ({ id: e.id, name: e.name })), server: judged, project, copyFrom: copy?.key };
    void adder.add(request).then((outcomes) => settle(outcomes, request));
  }

  function done() {
    const stillAdded = adder.outcomes.some((o) => o.status === "added" && !adder.removed.has(o.engineId));
    if (stillAdded && adder.request) onAdded(groupOf(adder.outcomes, adder.request, adder.removed));
    else onCancel();
  }

  /** The one line under the rows: what is being asked, what it takes, or why Add is off. */
  function caption(): string | null {
    switch (verdict.status) {
      case "idle":
        return null;
      case "checking":
        return CHECKING;
      case "timeout":
        return CHECK_TIMEOUT;
      case "failed":
        return copy ? copySourceLine(verdict.code) : addRefusalLine(verdict.code, { engine: "", server: server?.name ?? "" });
      case "ready":
        if (entryRefused) return FIX_MARKED;
        if (pickedEngines.length > 0) {
          const names = pickedEngines.map((e) => e.name);
          return copy ? copyPreviewLine({ server: copy.name, engine: joinNames(names) }) : addsToLine(names);
        }
        if (anyCanTake) return CHOOSE_ENGINE;
        return inRepository ? NO_ENGINE_IN_REPOSITORY : NO_ENGINE;
    }
  }
  const line = caption();

  if (adder.request !== null) {
    return (
      <ResultRows
        server={adder.request.server}
        engines={engines.filter((e) => adder.request!.engines.some((r) => r.id === e.id))}
        outcomes={adder.outcomes}
        adding={adder.adding || adder.undoing.size > 0}
        removed={adder.removed}
        undoing={adder.undoing}
        undoRefused={adder.undoRefused}
        inRepository={adder.request.project !== undefined}
        onUndo={(id) => void adder.undo(id).then((changed) => changed && onChanged?.())}
        onRetry={(id) => void adder.retry(id).then((outcomes) => settle(outcomes, adder.request!))}
        onDone={done}
      />
    );
  }

  return (
    // Not a <form>: the Registry search under the paste box is one, and a form inside a form would send its Enter to Add.
    <div className="flex flex-col gap-5">
      {copy ? (
        <p className={sectionHeadClass}>{copyingLine(copy.name)}</p>
      ) : (
        <PasteBox
          value={text}
          refusal={read && !read.ok ? read.refusal.code : null}
          onChange={onText}
          onReadNow={() => {
            if (commit(text)?.ok) setFocusName(true);
          }}
          onRegistryFill={(listed) => {
            const written = serialiseServer(listed);
            setText(written);
            commit(written);
            setFromRegistry(true);
          }}
          registryApi={registryApi}
        />
      )}

      {server && (
        <>
          <ReadBackCard
            reading={reading}
            server={server}
            onChange={setServer}
            fields={verdict.status === "ready" && check ? check.fields : []}
            findings={verdict.status === "ready" && check ? check.findings : []}
            nameRef={nameRef}
          />
          {repository && <SaveIn value={scope} onChange={setScope} />}
          <EngineTickRows
            engines={engines}
            unreadable={enginesUnreadable}
            check={check}
            ticked={ticked}
            serverName={server.name}
            inRepository={inRepository}
            blockedBy={entryRefused ? captionId : undefined}
            onToggle={(id, on) => setTouched((t) => ({ ...t, [id]: on }))}
          />
          {/* Always drawn once there is a card, so a line that arrives later is announced. */}
          <p id={captionId} role="status" className={captionClass}>
            {line}
          </p>
          {copy && verdict.status === "ready" && copy.entry.literal_keys.length > 0 && (
            <p className={captionClass}>{copyValuesLine(copy.entry.literal_keys)}</p>
          )}
          {verdict.status === "ready" && !anyCanTake && !entryRefused && inRepository && (
            <div>
              <button type="button" className={miniBtnClass} onClick={() => setScope("global")}>
                {SAVE_IN_GLOBAL}
              </button>
            </div>
          )}
        </>
      )}

      <div className="flex gap-2">
        <button type="button" onClick={submit} disabled={!canAdd} aria-describedby={!canAdd && line ? captionId : undefined} className={`${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`}>
          {copy ? COPY : "Add"}
        </button>
        <button type="button" className={miniBtnClass} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
