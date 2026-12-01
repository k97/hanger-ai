import { useRef, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ArrowTopRightOnSquareIcon } from "./icons";
import { miniBtnClass } from "./miniButton";
import { captionClass, rowLabelClass, rowMonoClass, rowProseClass } from "./typeRoles";
import type { NewServer, RegistryResult, RegistrySearch as RegistryAnswer } from "../types/newServer";
import { registryErrorLine, registryRefusalLine } from "../utils/switchCopy";
import { timeAgo } from "../utils/timeAgo";

/** The two commands the search calls. The default is IPC; a specimen passes stubs. */
export interface RegistryApi {
  search: (query: string, page: string | null) => Promise<RegistryAnswer>;
  entry: (registryName: string, version: string) => Promise<NewServer>;
}

const liveApi: RegistryApi = {
  search: (query, page) => invoke<RegistryAnswer>("search_mcp_registry", { query, cursor: page }),
  entry: (registryName, version) => invoke<NewServer>("get_mcp_registry_entry", { registryName, version }),
};

export interface RegistrySearchProps {
  /** Receives the exact version's entry, to fill the add form. */
  onFill: (server: NewServer) => void;
  api?: RegistryApi;
  /** An answer already in hand, so a specimen can show rows without IPC. */
  initial?: { query: string; answer: RegistryAnswer };
}

const code = (e: unknown) => (typeof e === "string" ? e : "");
const linkText = (u: string) => u.replace(/^https?:\/\//, "").replace(/\/$/, "");
const rowKey = (r: RegistryResult) => `${r.registry_name}@${r.version}`;

export default function RegistrySearch({ onFill, api = liveApi, initial }: RegistrySearchProps) {
  const [text, setText] = useState(initial?.query ?? "");
  // The query the shown answer belongs to, so "No servers match" names what was asked, not what is typed now.
  const [asked, setAsked] = useState(initial?.query ?? "");
  const [results, setResults] = useState<RegistryResult[]>(initial?.answer.results ?? []);
  const [nextPage, setNextPage] = useState<string | null>(initial?.answer.next_cursor ?? null);
  const [answered, setAnswered] = useState(initial !== undefined);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [rowError, setRowError] = useState<Record<string, string>>({});

  // Only the latest request may write: an older, slower answer would show the wrong query's rows.
  const latest = useRef(0);
  const fetching = useRef(new Set<string>());

  async function run(query: string, from: string | null) {
    const id = ++latest.current;
    setPending(true);
    setError(null);
    try {
      const a = await api.search(query, from);
      if (id !== latest.current) return;
      setResults((prev) => (from === null ? a.results : [...prev, ...a.results]));
      setNextPage(a.next_cursor);
      setAsked(query);
      setAnswered(true);
    } catch (e) {
      if (id === latest.current) setError(registryErrorLine(code(e)));
    } finally {
      if (id === latest.current) setPending(false);
    }
  }

  function submit(e: FormEvent) {
    e.preventDefault();
    const q = text.trim();
    if (q !== "") void run(q, null);
  }

  async function pick(r: RegistryResult) {
    const k = rowKey(r);
    if (fetching.current.has(k)) return;
    fetching.current.add(k);
    setRowError((m) => ({ ...m, [k]: "" }));
    try {
      onFill(await api.entry(r.registry_name, r.version));
    } catch (e) {
      setRowError((m) => ({ ...m, [k]: registryRefusalLine(code(e)) }));
    } finally {
      fetching.current.delete(k);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <form onSubmit={submit} className="flex flex-col gap-1">
        <label className="flex flex-col gap-1">
          <span className={rowLabelClass}>Search the MCP Registry</span>
          <input
            type="search"
            placeholder="Server name or keyword"
            value={text}
            onChange={(e) => setText(e.target.value)}
            className="w-full h-[28px] px-2.5 rounded-control border border-line-2 bg-page text-base-app text-ink-1 font-sans placeholder:text-ink-3"
          />
        </label>
        <p className={captionClass}>Searches the official MCP Registry. Hanger adds only an exact version.</p>
      </form>

      {pending && <p className={captionClass}>Searching the MCP Registry.</p>}
      {error && (
        <p role="alert" className="text-small text-state-danger leading-caption">
          {error}
        </p>
      )}
      {answered && !error && results.length === 0 && !pending && <p className={captionClass}>No servers match {asked}.</p>}

      {results.length > 0 && (
        <ul className="flex flex-col divide-y divide-line">
          {results.map((r) => {
            const k = rowKey(r);
            const why = r.refused ? registryRefusalLine(r.refused) : rowError[k];
            return (
              <li key={k} className="flex flex-col gap-1 py-2.5 first:pt-0">
                <div className="flex items-baseline justify-between gap-2">
                  <span className={`${rowMonoClass} truncate`}>{r.registry_name}</span>
                  <span className={`${captionClass} shrink-0`}>{r.version}</span>
                </div>
                {r.description && <p className={rowProseClass}>{r.description}</p>}
                <div className={`${captionClass} flex items-center gap-2 min-w-0`}>
                  {r.repository_url && (
                    <button
                      type="button"
                      onClick={() => openUrl(r.repository_url!).catch(() => {})}
                      className="inline-flex items-center gap-1 min-w-0 text-ink-2 hover:text-ink-1 cursor-pointer"
                    >
                      <span className="truncate">{linkText(r.repository_url)}</span>
                      <ArrowTopRightOnSquareIcon size={11} aria-hidden="true" className="text-ink-3 shrink-0" />
                    </button>
                  )}
                  {r.published_at && <span className="shrink-0">{timeAgo(new Date(r.published_at), new Date())}</span>}
                </div>
                {r.refused ? (
                  <p className={captionClass}>{why}</p>
                ) : (
                  <div className="flex flex-col gap-1">
                    <div>
                      <button type="button" className={miniBtnClass} onClick={() => void pick(r)}>
                        Use
                      </button>
                    </div>
                    {why && <p className="text-small text-state-danger leading-caption">{why}</p>}
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}

      {nextPage !== null && (
        <div>
          <button type="button" disabled={pending} className={miniBtnClass} onClick={() => void run(asked, nextPage)}>
            More results
          </button>
        </div>
      )}
    </div>
  );
}
