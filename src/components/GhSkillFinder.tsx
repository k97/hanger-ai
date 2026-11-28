import { useState } from "react";
import { ChevronRightIcon } from "./icons";
import { miniBtnClass } from "./miniButton";
import { captionClass, rowProseClass } from "./typeRoles";
import { GH_STATUS_LINES, ghFailureLine } from "../utils/ghSkillCopy";
import { starsLine } from "../utils/prose";
import type { GhSearch, GhSearchHit, GhStatus } from "../types/vendorCli";

/** What the inspector's selection compares a result by. */
export const ghHitKey = (hit: GhSearchHit) => `${hit.repo}#${hit.name}`;

type Answer = { kind: "pending" } | { kind: "failed"; line: string } | { kind: "done"; query: string; reply: GhSearch };

/**
 * Find on GitHub, at the head of Global's Skills group (layout C of
 * docs/design-ref-prototypes/2026-11-28-skill-surface-options.html): closed
 * until asked, then a field above gh's results. The results are not
 * inventory, so the engine lens and the link-state filters do not touch
 * them, and every figure here is gh's own reply.
 */
export default function GhSkillFinder({
  status,
  failure,
  search,
  selectedKey,
  onPreview,
}: {
  /** `null` until `get_gh_skills` answers, and when it errs. */
  status: GhStatus | null;
  /** The ruled line for a `get_gh_skills` that errs. */
  failure: string | null;
  search: (query: string) => Promise<GhSearch>;
  /** The result the inspector shows, by `ghHitKey`. */
  selectedKey: string | null;
  onPreview: (hit: GhSearchHit) => void;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [answer, setAnswer] = useState<Answer | null>(null);

  const statusLine = status !== null ? GH_STATUS_LINES[status] : failure;
  const canSearch = status === null || status === "ready";

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    const q = query.trim();
    if (!q || !canSearch) return;
    setAnswer({ kind: "pending" });
    search(q).then(
      (reply) => setAnswer({ kind: "done", query: q, reply }),
      (err) => setAnswer({ kind: "failed", line: ghFailureLine(err) })
    );
  };

  return (
    <div className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex items-center gap-2 h-8 px-2.5 text-left font-sans text-small font-medium text-ink-3 hover:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer"
      >
        <ChevronRightIcon
          size={12}
          aria-hidden="true"
          className={`shrink-0 transition-transform duration-hover ease-spring ${open ? "rotate-90" : ""}`}
        />
        Find on GitHub
      </button>
      {open && (
        <div className="flex flex-col gap-2 px-2.5 pb-2">
          <form onSubmit={submit}>
            <input
              type="search"
              value={query}
              disabled={!canSearch}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search skills on GitHub"
              aria-label="Search skills on GitHub"
              className="w-full h-8 px-3 rounded-pill border border-transparent bg-plane text-small text-ink-1 placeholder:text-ink-3 focus:border-line-2 focus:bg-page transition-colors duration-hover font-sans disabled:opacity-50"
            />
          </form>
          {statusLine && (
            <p data-testid="gh-finder-status" className={captionClass}>
              {statusLine}
            </p>
          )}
          {answer?.kind === "pending" && <p className={captionClass}>Searching GitHub</p>}
          {answer?.kind === "failed" && (
            <p data-testid="gh-finder-failure" className={`${captionClass} text-state-danger`}>
              {answer.line}
            </p>
          )}
          {answer?.kind === "done" && answer.reply.count === 0 && (
            <p className={captionClass}>{`No skills on GitHub match "${answer.query}".`}</p>
          )}
          {answer?.kind === "done" &&
            answer.reply.hits.map((hit) => (
              <div
                key={ghHitKey(hit)}
                data-testid="gh-hit"
                aria-current={ghHitKey(hit) === selectedKey ? "true" : undefined}
                className={`flex items-start gap-3 rounded-inner px-2.5 py-2 ${
                  ghHitKey(hit) === selectedKey ? "bg-tint-plane" : "hover:bg-plane"
                }`}
              >
                <div className="min-w-0 flex-1">
                  <div className={`${rowProseClass} text-ink-1 truncate`}>
                    <span className="font-medium">{hit.name}</span>
                    <span className="text-ink-3">{` · ${hit.repo} · ${starsLine(hit.stars)}`}</span>
                  </div>
                  <p className={`${captionClass} line-clamp-2`}>{hit.description}</p>
                </div>
                <button type="button" onClick={() => onPreview(hit)} className={`${miniBtnClass} shrink-0`}>
                  Preview
                </button>
              </div>
            ))}
        </div>
      )}
    </div>
  );
}
