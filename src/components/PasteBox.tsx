import { useId, useState, type ClipboardEvent, type KeyboardEvent } from "react";
import RegistrySearch, { type RegistryApi } from "./RegistrySearch";
import { ChevronRightIcon } from "./icons";
import { miniBtnClass } from "./miniButton";
import { captionClass, rowLabelClass } from "./typeRoles";
import { PASTE_EXAMPLES, PASTE_REFUSAL_LINES } from "../utils/addScreenCopy";
import { PASTE_LIMIT_BYTES, parsePaste, type PasteRefusalCode } from "../utils/pasteServer";
import type { NewServer } from "../types/newServer";

/**
 * The Add server screen's one text box (docs/plans/2026-12-01-add-server-redesign.md, 7.1 and 7.4): what the person
 * holds, a command, a URL or a JSON block, three example chips, and the Registry as a quiet second route. It keeps
 * nothing: the text is the screen's, never stored, and an over-limit paste or typing is refused before it is kept.
 */

export interface PasteBoxProps {
  value: string;
  /** Why the text was not read, from the parser; `null` when it was, or when nothing is there. */
  refusal: PasteRefusalCode | null;
  /** `paste` and `now` are read at once by the screen; `type` waits for a pause. */
  onChange: (text: string, how: "type" | "paste" | "now") => void;
  /** Enter or Command+Enter: read what is there now and move on to the card. */
  onReadNow: () => void;
  /** The exact version a Registry listing resolves to, to be written into the box by the screen. */
  onRegistryFill: (server: NewServer) => void;
  registryApi?: RegistryApi;
}

const encoder = new TextEncoder();
// Bytes are never fewer than UTF-16 units, so a short string is not encoded.
const tooLarge = (text: string) => text.length > PASTE_LIMIT_BYTES || encoder.encode(text).length > PASTE_LIMIT_BYTES;

export default function PasteBox({ value, refusal, onChange, onReadNow, onRegistryFill, registryApi }: PasteBoxProps) {
  const id = useId();
  const [oversize, setOversize] = useState(false);
  const [registryOpen, setRegistryOpen] = useState(false);
  // The next change event after a paste is the paste; the box reads it at once.
  const [pasted, setPasted] = useState(false);

  const shown: PasteRefusalCode | null = oversize ? "too_large" : refusal;
  const line = shown ? PASTE_REFUSAL_LINES[shown] : null;
  const lineId = `${id}-why`;

  function change(text: string) {
    if (tooLarge(text)) {
      setOversize(true);
      return;
    }
    setOversize(false);
    onChange(text, pasted ? "paste" : "type");
    setPasted(false);
  }

  function paste(e: ClipboardEvent<HTMLTextAreaElement>) {
    const text = e.clipboardData.getData("text");
    // The text lands in the box with the person's selection replaced, so the whole result may be over even when
    // the clip is not; `change` checks that. A clip over the limit alone is refused here, unstored.
    if (tooLarge(text)) {
      e.preventDefault();
      setOversize(true);
      return;
    }
    setPasted(true);
  }

  function keyDown(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (e.key !== "Enter" || e.shiftKey) return;
    // Enter reads only a line that already reads, so a JSON block can still be typed; Command+Enter always reads.
    if (e.metaKey || e.ctrlKey || parsePaste(value).ok) {
      e.preventDefault();
      onReadNow();
    }
  }

  return (
    <div className="flex flex-col gap-2">
      <label className="flex flex-col gap-1">
        <span className={rowLabelClass}>Paste a command, URL or JSON</span>
        <textarea
          rows={4}
          spellCheck={false}
          value={value}
          aria-invalid={line ? true : undefined}
          aria-describedby={line ? lineId : undefined}
          onChange={(e) => change(e.target.value)}
          onPaste={paste}
          onKeyDown={keyDown}
          className="w-full px-2.5 py-1.5 rounded-control border border-line-2 bg-page text-ink-1 font-mono text-small leading-code resize-y placeholder:text-ink-3"
        />
      </label>
      {line && (
        <p id={lineId} role="status" className="text-small text-state-danger leading-caption">
          {line}
        </p>
      )}
      {value === "" && !line && (
        <>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["npx command", PASTE_EXAMPLES.command],
                ["Remote URL", PASTE_EXAMPLES.url],
                ["JSON from a README", PASTE_EXAMPLES.json],
              ] as const
            ).map(([label, example]) => (
              <button key={label} type="button" className={miniBtnClass} onClick={() => onChange(example, "now")}>
                {label}
              </button>
            ))}
          </div>
          <p className={captionClass}>Hanger reads it and fills in the rest.</p>
        </>
      )}
      <div className="flex flex-col gap-3">
        <button
          type="button"
          aria-expanded={registryOpen}
          onClick={() => setRegistryOpen((open) => !open)}
          className="inline-flex items-center gap-1.5 self-start text-base-app text-ink-3 hover:text-ink-1 cursor-pointer"
        >
          <ChevronRightIcon size={12} aria-hidden="true" className={registryOpen ? "rotate-90" : undefined} />
          Search the MCP Registry
        </button>
        {registryOpen && (
          <RegistrySearch
            onFill={(server) => {
              // The listing is now in the box and the card reads it: the search has done its job.
              setRegistryOpen(false);
              onRegistryFill(server);
            }}
            api={registryApi}
          />
        )}
      </div>
    </div>
  );
}
