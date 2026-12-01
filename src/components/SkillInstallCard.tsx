import { useEffect, useState } from "react";
import { ChevronDownIcon, ChevronRightIcon } from "./icons";
import { miniBtnClass } from "./miniButton";
import { captionClass, quietLineClass, rowMonoClass, rowValueClass } from "./typeRoles";
import { INSTALL_CARD_WARNING, bytesLabel, installFileFailureLine, installFlagLine, installReadingLine } from "../utils/proposalCopy";
import { countNoun, joinNames } from "../utils/prose";
import type { FileChangeStatus, InstallFile, InstallFileText, Preview } from "../types/mcpProposals";

/**
 * The card an install proposal draws in the approval band: where the skill comes from and goes, every file with its
 * size and type, and each text file's text, which the person reads before they approve. Third-party text throughout:
 * every file name and every line is drawn as a text node, never as markup (`no-markup-sinks-in-ask.test.ts` names
 * this file), and every line has already passed `clean_text` in the backend. Every figure is the backend's.
 *
 * `SKILL.md` opens at once, whole. A script opens at once at its first 200 lines and says it runs code. Any other text
 * file opens when asked, at its first 200 lines, and "Show all" reads the rest. A binary file is a row with no body.
 * The reader is a prop, so the Design system page and the tests feed it fixtures and the band passes the real command.
 */

export type ReadInstallFile = (proposalId: string, path: string, full: boolean) => Promise<InstallFileText>;

const KIND_LABEL: Record<InstallFile["kind"], string> = { text: "Text", script: "Script", binary: "Binary" };
/** An Update's mark on a file, against the install record (`ChangeStatus` in `approve.rs`): the backend's word for it. */
const STATUS_LABEL: Record<FileChangeStatus, string> = { new: "New", changed: "Changed", removed: "Removed", unchanged: "Unchanged" };

/** A tag beside a file's name; a warning-toned one is a flag the person should see. */
const tagClass = "font-sans text-small leading-caption";

type Body = { status: "loading" } | { status: "ok"; text: InstallFileText } | { status: "error"; code: string };

function FileBody({ id, path, whole, readFile }: { id: string; path: string; whole: boolean; readFile: ReadInstallFile }) {
  const [full, setFull] = useState(whole);
  const [body, setBody] = useState<Body>({ status: "loading" });
  useEffect(() => {
    let live = true;
    setBody({ status: "loading" });
    readFile(id, path, full)
      .then((text) => live && setBody({ status: "ok", text }))
      .catch((error: unknown) => live && setBody({ status: "error", code: typeof error === "string" ? error : "" }));
    return () => {
      live = false;
    };
  }, [id, path, full, readFile]);

  if (body.status === "loading") return <p className={`${captionClass} px-2.5 pb-2`}>{installReadingLine()}</p>;
  if (body.status === "error") return <p className={`${captionClass} px-2.5 pb-2`}>{installFileFailureLine(body.code)}</p>;
  const { text } = body;
  return (
    <div className="flex flex-col gap-1 px-2.5 pb-2">
      <pre className="font-mono text-small text-ink-1 leading-code whitespace-pre-wrap break-all bg-plane rounded-inner px-2 py-1.5 max-h-72 overflow-y-auto">
        {text.lines.map((line, i) => (
          <div key={i}>{line === "" ? " " : line}</div>
        ))}
      </pre>
      {text.truncated && (
        <div className="flex items-center gap-2">
          <span className={captionClass}>{text.shown_lines < text.total_lines ? `Showing ${text.shown_lines} of ${text.total_lines} lines` : "Long lines are cut."}</span>
          <button type="button" className={miniBtnClass} onClick={() => setFull(true)}>
            Show all
          </button>
        </div>
      )}
    </div>
  );
}

/** A file's mark under an Update; an install's rows have none. */
function Mark({ status }: { status: FileChangeStatus | undefined }) {
  if (status === undefined) return null;
  return <span className={`${tagClass} ${status === "unchanged" ? "text-ink-3" : "text-ink-1"}`}>{STATUS_LABEL[status]}</span>;
}

function FileRow({ id, file, status, readFile }: { id: string; file: InstallFile; status?: FileChangeStatus; readFile: ReadInstallFile }) {
  // SKILL.md and every script open at once; the rest open when asked. A binary file never opens.
  const [open, setOpen] = useState(file.path === "SKILL.md" || file.kind === "script");
  const tags = (
    <>
      <span className={`${tagClass} ${file.kind === "binary" ? "text-state-warning" : "text-ink-3"}`}>{KIND_LABEL[file.kind]}</span>
      {file.runs_code && <span className={`${tagClass} text-state-warning`}>Runs code</span>}
      {file.executable && <span className={`${tagClass} text-ink-3`}>Executable</span>}
      <span className={`${tagClass} text-ink-3`}>{bytesLabel(file.size)}</span>
      <Mark status={status} />
    </>
  );
  if (file.kind === "binary") {
    return (
      <li data-file={file.path} className="px-2.5 py-1.5 flex flex-col gap-0.5">
        <div className="flex flex-wrap items-baseline gap-x-2">
          <span className={`${rowMonoClass} break-all`}>{file.path}</span>
          {tags}
        </div>
        <p className={captionClass}>Hanger doesn't show its contents.</p>
      </li>
    );
  }
  return (
    <li data-file={file.path}>
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="w-full text-left flex flex-wrap items-baseline gap-x-2 px-2.5 py-1.5 cursor-pointer hover:bg-plane-2">
        <span className="text-ink-3 self-center">{open ? <ChevronDownIcon size={12} aria-hidden="true" /> : <ChevronRightIcon size={12} aria-hidden="true" />}</span>
        <span className={`${rowMonoClass} break-all`}>{file.path}</span>
        {tags}
      </button>
      {open && <FileBody id={id} path={file.path} whole={file.path === "SKILL.md"} readFile={readFile} />}
    </li>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <>
      <dt className={captionClass}>{label}</dt>
      <dd className={`${rowValueClass} break-all`}>{value}</dd>
    </>
  );
}

export default function SkillInstallCard({ preview, readFile }: { preview: Preview; readFile: ReadInstallFile }) {
  const { target, change } = preview;
  if (target.kind !== "skill_install" || change.type !== "install_skill") return null;
  // An Update marks each file against the install record; the files the new folder lacks are rows of their own, with no body.
  const update = change.flags.find((flag) => flag.type === "update");
  const marks = new Map((update?.changes ?? []).map((c) => [c.path, c.status] as const));
  return (
    <div data-testid="skill-install-card" className="flex flex-col gap-2 font-sans">
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5">
        <Fact label="Source" value={target.repo} />
        <Fact label="Commit" value={target.commit_short} />
        {change.query !== null && <Fact label="Found by" value={change.query} />}
        <Fact label="Goes in" value={`~/.agents/skills/${target.name}`} />
        {target.engines.length > 0 && <Fact label="Read by" value={joinNames(target.engines)} />}
        <Fact label="Files" value={String(change.file_count)} />
        <Fact label="Size" value={bytesLabel(change.total_bytes)} />
      </dl>
      <p className={quietLineClass}>{INSTALL_CARD_WARNING}</p>
      {change.runs_code_count > 0 && (
        <p className={`${quietLineClass} text-state-warning`}>{`${countNoun(change.runs_code_count, "file", "files")} can run code.`}</p>
      )}
      {change.flags.map((flag, i) => {
        const line = installFlagLine(flag, target.name);
        return line === null ? null : (
          <p key={i} className={quietLineClass}>
            {line}
          </p>
        );
      })}
      <ul className="border border-line rounded-inner bg-card overflow-hidden [&>*+*]:border-t [&>*+*]:border-line">
        {change.files.map((file) => (
          <FileRow key={file.path} id={preview.id} file={file} status={marks.get(file.path)} readFile={readFile} />
        ))}
        {(update?.changes ?? [])
          .filter((c) => c.status === "removed")
          .map((c) => (
            <li key={`removed:${c.path}`} data-file={c.path} className="px-2.5 py-1.5 flex flex-wrap items-baseline gap-x-2">
              <span className={`${rowMonoClass} break-all`}>{c.path}</span>
              <Mark status={c.status} />
            </li>
          ))}
      </ul>
    </div>
  );
}
