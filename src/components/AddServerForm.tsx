import { useEffect, useId, useMemo, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import DisclosureBanner from "./DisclosureBanner";
import EngineLabel from "./EngineLabel";
import { PlusIcon, XMarkIcon } from "./icons";
import Tooltip from "./Tooltip";
import { Switch } from "./ui/switch";
import { miniBtnClass, miniBtnFillClass } from "./miniButton";
import { captionClass, rowLabelClass, sectionHeadClass } from "./typeRoles";
import type { SwitchReply } from "../types/engineContext";
import type { ConfigFinding, EnvRef, HeaderRef, NewServer, UrlTransport } from "../types/newServer";
import { SECRET_FIX, UNPINNED_FIX, secretProblem, unpinnedWarningLine } from "../utils/configFindingCopy";
import { addFailureLine, failureLine, readOnlyLine } from "../utils/switchCopy";

/** An engine the form may add to. The caller passes the first-cut engines only. */
export interface AddEngine {
  id: string;
  name: string;
  engineKey: string | null;
  /** A `SwitchFailure` code (`no_entry_write`) when Hanger can't write this engine's entries yet, or `repo_file_tracked` when git tracks its file in the repository. */
  refused?: string;
}

/** The two commands the form calls. The default is IPC; a specimen passes stubs. */
export interface AddServerApi {
  check: (server: NewServer) => Promise<ConfigFinding[]>;
  /** `project`: the repository's path, when the server goes into its own file. `copyFrom`: the registration key of the server being copied. */
  add: (engineId: string, server: NewServer, project?: string, copyFrom?: string) => Promise<SwitchReply>;
}

const liveApi: AddServerApi = {
  check: (server) => invoke<ConfigFinding[]>("check_mcp_server_entry", { server }),
  add: (engineId, server, project, copyFrom) =>
    invoke<SwitchReply>("add_mcp_server", {
      engineId,
      server,
      ...(project !== undefined && { project }),
      ...(copyFrom !== undefined && { copyFrom }),
    }),
};

/** Where the form was opened from a repository's view: the "Save in" choice appears, and "This repository" uses these engines. */
export interface AddRepository {
  path: string;
  /** The repository's own engines: `refused` from each add target's `can_add_in_project`. */
  engines: AddEngine[];
}

export interface AddServerFormProps {
  engines: AddEngine[];
  repository?: AddRepository;
  /** Fills the fields: a Registry entry or another engine's server. */
  initial?: NewServer;
  /** The registration key of the server `initial` was read from: the backend carries its non-secret literals. */
  copyFrom?: string;
  /** Called once the engine has the server; the caller owns the notice and its Undo. */
  /** `project` is the repository path when it went into the repository's own file. */
  onAdded: (reply: SwitchReply, engine: AddEngine, server: NewServer, project?: string) => void;
  onCancel: () => void;
  api?: AddServerApi;
  /** The submit button's label; a copy says "Copy". */
  submitLabel?: string;
  /** Drawn above the fields, from the engine chosen so far. */
  preview?: (engine: AddEngine | undefined) => ReactNode;
  /** The add targets could not be read: an empty list is then Hanger's failure, not a finding. */
  enginesUnreadable?: boolean;
}

const TRACKED = "repo_file_tracked";

type HeaderRow = { name: string; var: string; bearer: boolean };

const inputClass =
  "w-full px-2.5 rounded-control border border-line-2 bg-page text-base-app text-ink-1 font-sans placeholder:text-ink-3";
const lineInputClass = `${inputClass} h-[28px]`;
const kindClass = (on: boolean) =>
  `h-[26px] px-2.5 rounded-control text-small cursor-pointer transition-colors duration-hover ease-spring ${
    on ? "bg-plane-2 text-ink-1" : "text-ink-3 hover:text-ink-1"
  }`;

const isAuthorization = (name: string) => name.trim().toLowerCase() === "authorization";

function build(
  name: string,
  kind: "command" | "url",
  command: string,
  argsText: string,
  url: string,
  transport: UrlTransport,
  env: EnvRef[],
  headers: HeaderRow[],
): NewServer {
  return {
    name,
    launch:
      kind === "command"
        ? {
            kind: "command",
            command,
            args: argsText
              .split("\n")
              .map((a) => a.trim())
              .filter(Boolean),
          }
        : { kind: "url", url, transport },
    env: kind === "command" ? env.filter((e) => e.key !== "" || e.var !== "") : [],
    headers:
      kind === "url"
        ? headers
            .filter((h) => h.name !== "" || h.var !== "")
            .map(
            (h): HeaderRef => ({
              name: h.name,
              var: h.var,
              scheme: h.bearer && isAuthorization(h.name) ? "bearer" : "raw",
            }),
          )
        : [],
  };
}

export default function AddServerForm({
  engines: userEngines,
  repository,
  initial,
  copyFrom,
  onAdded,
  onCancel,
  api = liveApi,
  submitLabel = "Add",
  preview,
  enginesUnreadable = false,
}: AddServerFormProps) {
  const formId = useId();
  const [name, setName] = useState(initial?.name ?? "");
  const [kind, setKind] = useState<"command" | "url">(initial?.launch.kind ?? "command");
  const [command, setCommand] = useState(initial?.launch.kind === "command" ? initial.launch.command : "");
  const [argsText, setArgsText] = useState(() => {
    // A NewServer's arguments are the form's own, not a registration row's raw ones (allowlisted in no-launch-args-in-ipc).
    const launch = initial?.launch;
    return launch?.kind === "command" ? launch.args.join("\n") : "";
  });
  const [url, setUrl] = useState(initial?.launch.kind === "url" ? initial.launch.url : "");
  // The form has no control for the transport: it keeps what the entry said, and the backend answers SSE.
  const transport: UrlTransport = initial?.launch.kind === "url" ? initial.launch.transport : "streamable-http";
  const [env, setEnv] = useState<EnvRef[]>(initial?.env ?? []);
  const [headers, setHeaders] = useState<HeaderRow[]>(
    (initial?.headers ?? []).map((h) => ({ name: h.name, var: h.var, bearer: h.scheme === "bearer" })),
  );
  const [scope, setScope] = useState<"user" | "repository">("user");
  const inRepository = repository !== undefined && scope === "repository";
  const engines = inRepository ? repository.engines : userEngines;
  const [engineId, setEngineId] = useState(engines.find((e) => !e.refused)?.id ?? "");
  // The targets can arrive after the form opens: pick one when the choice is empty or no longer offered.
  useEffect(() => {
    if (!engines.some((e) => e.id === engineId)) setEngineId(engines.find((e) => !e.refused)?.id ?? "");
  }, [engines, engineId]);
  const chooseScope = (next: "user" | "repository") => {
    setScope(next);
    setEngineId((next === "repository" && repository ? repository.engines : userEngines).find((e) => !e.refused)?.id ?? "");
  };
  const [findings, setFindings] = useState<ConfigFinding[]>([]);
  const [pending, setPending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // A refusal was about the engine it came from; a different engine or save-in scope voids it.
  useEffect(() => setFailure(null), [engineId, scope]);

  const engine = engines.find((e) => e.id === engineId);
  // Why an engine can't be picked: git's tracked-file line, else the switch's own.
  const refusedLine = (e: AddEngine) =>
    e.refused === TRACKED
      ? readOnlyLine(TRACKED, { engine: e.name, server: "" })
      : failureLine(e.refused ?? "", { engine: e.name, server: "" });
  // The repository's file is off the table when every engine Hanger can write there has git's hold on it.
  const writable = repository?.engines.filter((e) => e.refused !== "no_entry_write") ?? [];
  const repositoryOff = writable.length > 0 && writable.every((e) => e.refused === TRACKED);
  const server = useMemo(
    () => build(name, kind, command, argsText, url, transport, env, headers),
    [name, kind, command, argsText, url, transport, env, headers],
  );
  const launchFilled = kind === "command" ? command.trim() !== "" : url.trim() !== "";

  useEffect(() => {
    if (!launchFilled) {
      setFindings([]);
      return;
    }
    let stale = false;
    api
      .check(server)
      .then((f) => !stale && setFindings(f))
      .catch(() => !stale && setFindings([]));
    return () => {
      stale = true;
    };
  }, [server, launchFilled, api]);

  const canAdd = !pending && engine !== undefined && !engine.refused && name.trim() !== "" && launchFilled;

  async function submit() {
    if (!engine) return;
    setPending(true);
    setFailure(null);
    try {
      const project = inRepository ? repository.path : undefined;
      const reply = await api.add(engine.id, server, project, copyFrom);
      onAdded(reply, engine, server, project);
    } catch (e) {
      const code = typeof e === "string" ? e : "";
      // At repository scope a refused file is the tracked-file line, not the generic read-only one.
      setFailure(
        inRepository && code === "read_only"
          ? readOnlyLine("repo_file_tracked", { engine: engine.name, server: server.name })
          : addFailureLine(code, { engine: engine.name, server: server.name }),
      );
    } finally {
      setPending(false);
    }
  }

  const patchEnv = (i: number, patch: Partial<EnvRef>) =>
    setEnv((xs) => xs.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  const patchHeader = (i: number, patch: Partial<HeaderRow>) =>
    setHeaders((xs) => xs.map((x, j) => (j === i ? { ...x, ...patch } : x)));

  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (canAdd) void submit();
      }}
    >
      {repository && (
        <fieldset className="flex flex-col gap-1.5 min-w-0">
          <legend className={`${rowLabelClass} mb-1.5`}>Save in</legend>
          {(
            [
              ["user", "Your user settings"],
              ["repository", "This repository"],
            ] as const
          ).map(([value, label]) => {
            const off = value === "repository" && repositoryOff;
            const why = off ? readOnlyLine(TRACKED, { engine: "", server: "" }) : undefined;
            const choice = (
              <label className={`flex items-center gap-2 ${off ? "text-ink-3" : "text-ink-1 cursor-pointer"}`}>
                <input
                  type="radio"
                  name="save-in"
                  checked={scope === value}
                  disabled={off}
                  aria-description={why}
                  onChange={() => chooseScope(value)}
                />
                <span className="text-base-app">{label}</span>
              </label>
            );
            return why ? (
              <Tooltip key={value} label={why} placement="bottom">
                {choice}
              </Tooltip>
            ) : (
              <span key={value}>{choice}</span>
            );
          })}
        </fieldset>
      )}

      <fieldset className="flex flex-col gap-1.5 min-w-0">
        <legend className={`${rowLabelClass} mb-1.5`}>Add to</legend>
        {enginesUnreadable && userEngines.length === 0 && <p className={captionClass}>Hanger couldn't read the engines.</p>}
        {engines.map((e) => (
          <div key={e.id} className="flex flex-col gap-0.5">
            <label className={`flex items-center gap-2 ${e.refused ? "text-ink-3" : "text-ink-1 cursor-pointer"}`}>
              <input
                type="radio"
                name="add-to"
                checked={engineId === e.id}
                disabled={Boolean(e.refused)}
                aria-describedby={e.refused ? `add-to-${e.id}-why` : undefined}
                onChange={() => setEngineId(e.id)}
              />
              <EngineLabel engineKey={e.engineKey} engineName={e.name}>
                <span className="text-base-app">{e.name}</span>
              </EngineLabel>
            </label>
            {e.refused && (
              <span id={`add-to-${e.id}-why`} className={`${captionClass} pl-6`}>
                {refusedLine(e)}
              </span>
            )}
          </div>
        ))}
      </fieldset>

      {preview?.(engine)}

      <label className="flex flex-col gap-1">
        <span className={rowLabelClass}>Name</span>
        <input className={lineInputClass} value={name} onChange={(e) => setName(e.target.value)} />
      </label>

      <div role="group" aria-label="Kind" className="flex gap-1">
        <button type="button" aria-pressed={kind === "command"} className={kindClass(kind === "command")} onClick={() => setKind("command")}>
          Command
        </button>
        <button type="button" aria-pressed={kind === "url"} className={kindClass(kind === "url")} onClick={() => setKind("url")}>
          URL
        </button>
      </div>

      {kind === "command" ? (
        <>
          <label className="flex flex-col gap-1">
            <span className={rowLabelClass}>Command</span>
            <input className={`${lineInputClass} font-mono text-small`} value={command} onChange={(e) => setCommand(e.target.value)} />
          </label>
          <label className="flex flex-col gap-1">
            <span className={rowLabelClass}>Arguments</span>
            {/* One argument per line: an argument with a space in it survives the round trip. */}
            <textarea
              rows={2}
              className={`${inputClass} py-1.5 font-mono text-small resize-y`}
              value={argsText}
              onChange={(e) => setArgsText(e.target.value)}
            />
          </label>
        </>
      ) : (
        <label className="flex flex-col gap-1">
          <span className={rowLabelClass}>URL</span>
          <input className={`${lineInputClass} font-mono text-small`} value={url} onChange={(e) => setUrl(e.target.value)} />
        </label>
      )}

      {kind === "command" ? (
        <section className="flex flex-col gap-2">
          <h3 className={sectionHeadClass}>Environment variables</h3>
          {env.map((row, i) => (
            <div key={i} className="flex items-end gap-2">
              <label className="flex flex-col gap-1 flex-1 min-w-0">
                <span className={rowLabelClass}>Name the server sees</span>
                <input className={`${lineInputClass} font-mono text-small`} value={row.key} onChange={(e) => patchEnv(i, { key: e.target.value })} />
              </label>
              <label className="flex flex-col gap-1 flex-1 min-w-0">
                <span className={rowLabelClass}>Shell variable it reads</span>
                <input className={`${lineInputClass} font-mono text-small`} value={row.var} onChange={(e) => patchEnv(i, { var: e.target.value })} />
              </label>
              <button type="button" aria-label="Remove" className="h-[28px] px-1 text-ink-3 hover:text-ink-1 cursor-pointer" onClick={() => setEnv((xs) => xs.filter((_, j) => j !== i))}>
                <XMarkIcon size={12} aria-hidden="true" />
              </button>
            </div>
          ))}
          <div>
            <button type="button" className={miniBtnClass} onClick={() => setEnv((xs) => [...xs, { key: "", var: "" }])}>
              <PlusIcon size={12} aria-hidden="true" />
              Add variable
            </button>
          </div>
        </section>
      ) : (
        <section className="flex flex-col gap-2">
          <h3 className={sectionHeadClass}>Headers</h3>
          {headers.map((row, i) => (
            <div key={i} className="flex flex-col gap-1.5">
              <div className="flex items-end gap-2">
                <label className="flex flex-col gap-1 flex-1 min-w-0">
                  <span className={rowLabelClass}>Header</span>
                  <input className={`${lineInputClass} font-mono text-small`} value={row.name} onChange={(e) => patchHeader(i, { name: e.target.value })} />
                </label>
                <label className="flex flex-col gap-1 flex-1 min-w-0">
                  <span className={rowLabelClass}>Shell variable it reads</span>
                  <input className={`${lineInputClass} font-mono text-small`} value={row.var} onChange={(e) => patchHeader(i, { var: e.target.value })} />
                </label>
                <button type="button" aria-label="Remove" className="h-[28px] px-1 text-ink-3 hover:text-ink-1 cursor-pointer" onClick={() => setHeaders((xs) => xs.filter((_, j) => j !== i))}>
                  <XMarkIcon size={12} aria-hidden="true" />
                </button>
              </div>
              {isAuthorization(row.name) && (
                <div className="flex items-center gap-2">
                  <Switch id={`${formId}-bearer-${i}`} checked={row.bearer} onCheckedChange={(on) => patchHeader(i, { bearer: on })} />
                  <label htmlFor={`${formId}-bearer-${i}`} className={`${captionClass} cursor-pointer select-none`}>Send as a Bearer token</label>
                </div>
              )}
            </div>
          ))}
          <div>
            <button type="button" className={miniBtnClass} onClick={() => setHeaders((xs) => [...xs, { name: "", var: "", bearer: false }])}>
              <PlusIcon size={12} aria-hidden="true" />
              Add header
            </button>
          </div>
        </section>
      )}

      <div className="flex flex-col gap-1">
        {engine && (
          <p className={captionClass}>
            Hanger never asks for the secret itself. Enter the name of a shell variable that {engine.name} reads.
          </p>
        )}
        {engine?.id === "codex" && (
          <p className={captionClass}>{engine.name} passes a variable under its own name only, so both names must match.</p>
        )}
        <p className={captionClass}>An engine opened from Finder doesn't see variables set in a shell profile.</p>
      </div>

      {findings.map((f) => (
        <DisclosureBanner
          key={`${f.check}:${f.key}:${f.pattern}`}
          variant="warning"
          defaultOpen
          summary={f.check === "unpinned_package" ? unpinnedWarningLine(f.key) : secretProblem(f)}
        >
          {f.check === "unpinned_package" ? UNPINNED_FIX : SECRET_FIX}
        </DisclosureBanner>
      ))}

      {failure && (
        <p role="alert" className="text-small text-state-danger leading-caption">
          {failure}
        </p>
      )}

      <div className="flex gap-2">
        <button type="submit" disabled={!canAdd} className={`${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`}>
          {submitLabel}
        </button>
        <button type="button" className={miniBtnClass} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}
