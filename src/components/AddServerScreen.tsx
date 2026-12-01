import { useEffect, useMemo, useRef, useState } from "react";
import EngineTickRows, { SaveIn, tickedIds } from "./EngineTickRows";
import PasteBox from "./PasteBox";
import ReadBackCard from "./ReadBackCard";
import { miniBtnClass, miniBtnFillClass } from "./miniButton";
import type { RegistryApi } from "./RegistrySearch";
import { captionClass } from "./typeRoles";
import type { EntryGroup } from "../hooks/useMcpSwitch";
import { useAddServer, type AddApi } from "../hooks/useAddServer";
import { useNewServerCheck, type CheckApi } from "../hooks/useNewServerCheck";
import {
  CHECKING,
  CHECK_TIMEOUT,
  CHOOSE_ENGINE,
  NO_ENGINE,
  NO_ENGINE_IN_REPOSITORY,
  SAVE_IN_GLOBAL,
  addsToLine,
} from "../utils/addScreenCopy";
import { parsePaste, type PasteResult } from "../utils/pasteServer";
import { addRefusalLine } from "../utils/switchCopy";
import type { AddEngine, NewServer } from "../types/newServer";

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
  /** Called with what was written when the add is done. Nothing calls it yet: the result rows come with the next piece. */
  onAdded: (group: EntryGroup) => void;
  onCancel: () => void;
  api?: AddScreenApi;
  registryApi?: RegistryApi;
}

/** How long typing waits before the text is read. A paste, a chip and Enter read at once. */
const READ_PAUSE_MS = 400;

export default function AddServerScreen({ engines, enginesUnreadable, repository, onCancel, api, registryApi }: AddServerScreenProps) {
  const [text, setText] = useState("");
  const [read, setRead] = useState<PasteResult | null>(null);
  // The card's entry as the person has edited it; it starts over only when the text read is new.
  const [server, setServer] = useState<NewServer | null>(null);
  const [scope, setScope] = useState<"global" | "repository">(repository ? "repository" : "global");
  // The engines the person ticked or cleared by hand: `true` or `false`, kept across later verdicts.
  const [touched, setTouched] = useState<Record<string, boolean>>({});
  const [focusName, setFocusName] = useState(false);
  const readTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const lastRead = useRef("");
  const nameRef = useRef<HTMLInputElement>(null);

  const inRepository = scope === "repository" && repository !== undefined;
  const project = inRepository ? repository.path : undefined;
  const adder = useAddServer(api);
  // An entry with no name is not asked about: every engine would answer with the name's refusal.
  const judged = server !== null && server.name !== "" ? server : null;
  const verdict = useNewServerCheck(judged, { project }, api);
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
  const canAdd = verdict.status === "ready" && fieldsClear && pickedEngines.length > 0 && !adder.adding && judged !== null;
  const reading = read?.ok ? read.reading : null;

  function submit() {
    if (!canAdd || judged === null) return;
    void adder.add({ engines: pickedEngines.map((e) => ({ id: e.id, name: e.name })), server: judged, project });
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
        return addRefusalLine(verdict.code, { engine: "", server: server?.name ?? "" });
      case "ready":
        if (pickedEngines.length > 0) return addsToLine(pickedEngines.map((e) => e.name));
        if (anyCanTake) return CHOOSE_ENGINE;
        return inRepository ? NO_ENGINE_IN_REPOSITORY : NO_ENGINE;
    }
  }
  const line = caption();

  return (
    <form
      className="flex flex-col gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <PasteBox
        value={text}
        refusal={read && !read.ok ? read.refusal.code : null}
        onChange={onText}
        onReadNow={() => {
          if (commit(text)?.ok) setFocusName(true);
        }}
        onRegistryFill={() => {}}
        registryApi={registryApi}
      />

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
            onToggle={(id, on) => setTouched((t) => ({ ...t, [id]: on }))}
          />
          {line && <p className={captionClass}>{line}</p>}
          {verdict.status === "ready" && !anyCanTake && inRepository && (
            <div>
              <button type="button" className={miniBtnClass} onClick={() => setScope("global")}>
                {SAVE_IN_GLOBAL}
              </button>
            </div>
          )}
        </>
      )}

      <div className="flex gap-2">
        <button type="submit" disabled={!canAdd} className={`${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`}>
          Add
        </button>
        <button type="button" className={miniBtnClass} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}
