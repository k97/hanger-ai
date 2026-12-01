import { useId, useState } from "react";
import DisclosureBanner from "./DisclosureBanner";
import { PlusIcon, XMarkIcon } from "./icons";
import { miniBtnClass } from "./miniButton";
import { Switch } from "./ui/switch";
import { captionClass, rowLabelClass, sectionHeadClass } from "./typeRoles";
import { ENV_CAPTION, HEAD_COMMAND, HEAD_URL, NAME_REQUIRED, droppedLine, fieldLine, warningLine } from "../utils/addScreenCopy";
import { SECRET_FIX, UNPINNED_FIX, secretProblem, unpinnedWarningLine } from "../utils/configFindingCopy";
import type { PasteReading } from "../utils/pasteServer";
import type { ConfigFinding, EnvRef, FieldProblem, HeaderRef, Launch, NewServer } from "../types/newServer";

/**
 * What Hanger understood from the paste (docs/plans/2026-12-01-add-server-redesign.md, 7.1 and 7.3), as a card the
 * person can correct: the name, the variables and the headers. The launch is read-only, shown whole and wrapped, as
 * text and never as a link, so the line the person agrees to is the line that is written. Every refusal the judge
 * made sits under the field it is about. Nothing here holds a value: a pasted one was dropped before the card.
 */

export interface ReadBackCardProps {
  /** What the reader returned; `null` for a server read from a registration (a copy), which has no paste to explain. */
  reading: PasteReading | null;
  /** The entry as edited so far: it starts as `reading.server`. */
  server: NewServer;
  onChange: (server: NewServer) => void;
  /** The judge's refusals, by field. */
  fields: FieldProblem[];
  findings: ConfigFinding[];
  /** The name field, so the screen can move focus to it after a read. */
  nameRef?: React.Ref<HTMLInputElement>;
}

// One past the judge's caps (64 for a name, 128 for a variable or header name), so an over-long paste lands as
// over-cap and is refused rather than silently cut to a valid length.
const NAME_MAX = 65;
const IDENT_MAX = 129;

const inputClass =
  "w-full h-[28px] px-2.5 rounded-control border bg-page text-ink-1 font-sans text-base-app placeholder:text-ink-3";
const inputBorder = (bad: boolean) => (bad ? "border-state-danger" : "border-line-2");
const alertClass = "text-small text-state-danger leading-caption";
const isAuthorization = (name: string) => name.trim().toLowerCase() === "authorization";

// What draws as nothing, or moves what is around it: controls, format characters (bidi overrides and isolates,
// zero-width characters, the byte-order mark), line and paragraph separators, and the notation's own brackets so a
// pasted `‹U+202E›` cannot pass for the real thing.
const HIDDEN = /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\u2039\u203a]/gu;
const MARK = /(‹U\+[0-9A-F]{4,6}›)/;

/** `text` with each character that cannot be seen written as its code point, `‹U+202E›`. */
export function showCodePoints(text: string): string {
  return text.replace(HIDDEN, (c) => `‹U+${c.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")}›`);
}

/** The launch as one line, an argument with a space quoted and an empty one as `""`, so what is shown is what runs. */
export function runsLine(launch: Extract<Launch, { kind: "command" }>): string {
  const word = (s: string) => {
    const v = showCodePoints(s);
    return v === "" || /\s/.test(v) ? `"${v.replace(/(["\\])/g, "\\$1")}"` : v;
  };
  return [launch.command, ...launch.args].map(word).join(" ");
}

/** The launch line as text, with each code point's notation in a warning ink so it stands apart from the line. Never a link. */
export function LaunchText({ launch }: { launch: Launch }) {
  const line = launch.kind === "url" ? showCodePoints(launch.url) : runsLine(launch);
  return (
    <>
      {line
        .split(MARK)
        .filter((part) => part !== "")
        .map((part, i) =>
          MARK.test(part) ? (
            <span key={i} className="text-state-warning">
              {part}
            </span>
          ) : (
            part
          ),
        )}
    </>
  );
}

export default function ReadBackCard({ reading, server, onChange, fields, findings, nameRef }: ReadBackCardProps) {
  const id = useId();
  // A row whose key and variable differ shows both fields; the person can open them for another.
  const [split, setSplit] = useState<Record<number, boolean>>({});
  const problems = new Map(fields.map((f) => [f.field, f.code]));
  const warning = reading?.warnings[0];

  const setEnv = (env: EnvRef[]) => onChange({ ...server, env });
  const setHeaders = (headers: HeaderRef[]) => onChange({ ...server, headers });
  const patchEnv = (i: number, patch: Partial<EnvRef>) => setEnv(server.env.map((e, j) => (j === i ? { ...e, ...patch } : e)));
  const patchHeader = (i: number, patch: Partial<HeaderRef>) => setHeaders(server.headers.map((h, j) => (j === i ? { ...h, ...patch } : h)));

  /** A text field with the judge's line under it, tied to it for a screen reader. */
  function field(key: string, label: string, value: string, max: number, set: (v: string) => void, mono = false, ref?: React.Ref<HTMLInputElement>) {
    const code = problems.get(key);
    const lineId = `${id}-${key}`;
    return (
      <div className="flex flex-col gap-1 flex-1 min-w-0">
        <label className="flex flex-col gap-1">
          <span className={rowLabelClass}>{label}</span>
          <input
            ref={ref}
            value={value}
            maxLength={max}
            aria-invalid={code ? true : undefined}
            aria-describedby={code ? lineId : undefined}
            onChange={(e) => set(e.target.value)}
            className={`${inputClass} ${inputBorder(Boolean(code))} ${mono ? "font-mono text-small" : ""}`}
          />
        </label>
        {code && (
          <p id={lineId} role="status" className={alertClass}>
            {fieldLine(key, code)}
          </p>
        )}
      </div>
    );
  }

  const removeButton = (onClick: () => void) => (
    <button type="button" aria-label="Remove" className="h-[28px] px-1 text-ink-3 hover:text-ink-1 cursor-pointer" onClick={onClick}>
      <XMarkIcon size={12} aria-hidden="true" />
    </button>
  );

  const launch = server.launch;
  const launchProblem = problems.get("launch");

  return (
    <div className="flex flex-col gap-3 rounded-inner border border-line bg-card px-3.5 py-3">
      {reading && <p className={sectionHeadClass}>{launch.kind === "url" ? HEAD_URL : HEAD_COMMAND}</p>}
      {warning && <p className={captionClass}>{warningLine(warning.code)}</p>}

      {field("name", "Name", server.name, NAME_MAX, (name) => onChange({ ...server, name }), false, nameRef)}
      {server.name === "" && !problems.has("name") && <p className={captionClass}>{NAME_REQUIRED}</p>}

      <div className="flex flex-col gap-1.5">
        <span className={rowLabelClass}>{launch.kind === "url" ? "Connects to" : "Runs"}</span>
        <code className="font-mono text-small leading-code text-ink-1 break-all">
          <LaunchText launch={launch} />
        </code>
        {launchProblem && <p role="status" className={alertClass}>{fieldLine("launch", launchProblem)}</p>}
      </div>

      {launch.kind === "command" ? (
        <section className="flex flex-col gap-2">
          {server.env.map((row, i) => {
            const two = split[i] || row.key !== row.var;
            return (
              <div key={i} className="flex flex-col gap-1.5">
                <div className="flex items-start gap-2">
                  {two ? (
                    <>
                      {field(`env.${i}.key`, "Name the server sees", row.key, IDENT_MAX, (key) => patchEnv(i, { key }), true)}
                      {field(`env.${i}.var`, "Shell variable it reads", row.var, IDENT_MAX, (v) => patchEnv(i, { var: v }), true)}
                    </>
                  ) : (
                    // Both names are one: the common case, and the one no engine's rename limit touches.
                    field(
                      problems.has(`env.${i}.var`) && !problems.has(`env.${i}.key`) ? `env.${i}.var` : `env.${i}.key`,
                      "Variable",
                      row.key,
                      IDENT_MAX,
                      (v) => patchEnv(i, { key: v, var: v }),
                      true,
                    )
                  )}
                  <div className="pt-[22px]">{removeButton(() => setEnv(server.env.filter((_, j) => j !== i)))}</div>
                </div>
                {!two && (
                  <>
                    <p className={captionClass}>{ENV_CAPTION}</p>
                    <button
                      type="button"
                      className="self-start text-small text-ink-2 underline underline-offset-2 hover:text-ink-1 cursor-pointer"
                      onClick={() => setSplit((s) => ({ ...s, [i]: true }))}
                    >
                      Use a different shell variable
                    </button>
                  </>
                )}
              </div>
            );
          })}
          <div>
            <button type="button" className={miniBtnClass} onClick={() => setEnv([...server.env, { key: "", var: "" }])}>
              <PlusIcon size={12} aria-hidden="true" />
              Add variable
            </button>
          </div>
        </section>
      ) : (
        <section className="flex flex-col gap-2">
          <h3 className={sectionHeadClass}>Headers</h3>
          {server.headers.map((row, i) => (
            <div key={i} className="flex flex-col gap-1.5">
              <div className="flex items-start gap-2">
                {field(`header.${i}.name`, "Header", row.name, IDENT_MAX, (name) => patchHeader(i, { name }), true)}
                {field(`header.${i}.var`, "Shell variable it reads", row.var, IDENT_MAX, (v) => patchHeader(i, { var: v }), true)}
                <div className="pt-[22px]">{removeButton(() => setHeaders(server.headers.filter((_, j) => j !== i)))}</div>
              </div>
              {isAuthorization(row.name) && (
                <div className="flex items-center gap-2">
                  <Switch
                    id={`${id}-bearer-${i}`}
                    checked={row.scheme === "bearer"}
                    onCheckedChange={(on) => patchHeader(i, { scheme: on ? "bearer" : "raw" })}
                  />
                  <label htmlFor={`${id}-bearer-${i}`} className={`${captionClass} cursor-pointer select-none`}>
                    Send as a Bearer token
                  </label>
                </div>
              )}
            </div>
          ))}
          <div>
            <button
              type="button"
              className={miniBtnClass}
              onClick={() => setHeaders([...server.headers, { name: "", var: "", scheme: "raw" }])}
            >
              <PlusIcon size={12} aria-hidden="true" />
              Add header
            </button>
          </div>
        </section>
      )}

      {reading?.dropped.map((d) => (
        <p key={`${d.kind}:${d.name}`} className={captionClass}>
          {droppedLine(d)}
        </p>
      ))}

      {findings.map((f) => (
        <DisclosureBanner
          key={`${f.check}:${f.key}:${f.pattern}`}
          variant="warning"
          defaultOpen
          wrap
          summary={f.check === "unpinned_package" ? unpinnedWarningLine(f.key) : secretProblem(f, launch.kind)}
        >
          {f.check === "unpinned_package" ? UNPINNED_FIX : SECRET_FIX}
        </DisclosureBanner>
      ))}
    </div>
  );
}
