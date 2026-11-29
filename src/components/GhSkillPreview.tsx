import { useEffect, useState } from "react";
import { miniBtnFillClass } from "./miniButton";
import { captionClass, rowMonoClass, sectionHeadClass } from "./typeRoles";
import { GH_PREVIEW_WARNING, ghFailureLine, ghInstalledInStoreLine } from "../utils/ghSkillCopy";
import type { GhSearchHit } from "../types/vendorCli";

/**
 * A skill from GitHub as the inspector's subject: its own text as gh shows
 * it, the warning above that, and Install. It is no inventory asset, so it
 * reads its text itself and holds nothing else.
 */
export default function GhSkillPreview({
  hit,
  preview,
  onInstall,
  installing,
  installed = false,
  kept,
}: {
  hit: GhSearchHit;
  preview: (repo: string, skill: string) => Promise<string>;
  onInstall: () => void;
  /** An install, or another gh write, is running. */
  installing: boolean;
  /** The hit's folder is already in the global store. */
  installed?: boolean;
  /** Hanger is keeping a switched-off copy of the hit: Switch on replaces Install. */
  kept?: { onSwitchOn: () => void; busy?: boolean };
}) {
  const [answer, setAnswer] = useState<{ text: string } | { failure: string } | null>(null);

  useEffect(() => {
    let cancelled = false;
    setAnswer(null);
    preview(hit.repo, hit.name).then(
      (text) => !cancelled && setAnswer({ text }),
      (err) => !cancelled && setAnswer({ failure: ghFailureLine(err, hit.name) })
    );
    return () => {
      cancelled = true;
    };
  }, [hit.repo, hit.name, preview]);

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-[18px] flex flex-col gap-3 font-sans">
      <div className="flex items-center justify-between gap-3">
        <h3 className={`min-w-0 truncate ${sectionHeadClass}`}>{`${hit.name} from ${hit.repo}`}</h3>
        {installed ? (
          <span className={`${captionClass} shrink-0`}>{ghInstalledInStoreLine(hit.name)}</span>
        ) : kept ? (
          <button
            type="button"
            onClick={kept.onSwitchOn}
            disabled={kept.busy}
            className={`${miniBtnFillClass} shrink-0 disabled:opacity-50 disabled:cursor-default`}
          >
            Switch on
          </button>
        ) : (
          <button
            type="button"
            onClick={onInstall}
            disabled={installing}
            className={`${miniBtnFillClass} shrink-0 disabled:opacity-50 disabled:cursor-default`}
          >
            Install
          </button>
        )}
      </div>
      {!installed && kept && <p className={captionClass}>{`Hanger is keeping a switched-off copy of ${hit.name}.`}</p>}
      <p className={captionClass}>{GH_PREVIEW_WARNING}</p>
      {answer && "failure" in answer && (
        <p data-testid="gh-preview-failure" className={`${captionClass} text-state-danger`}>
          {answer.failure}
        </p>
      )}
      {answer && "text" in answer && (
        <pre
          data-testid="gh-preview-text"
          className={`${rowMonoClass} whitespace-pre-wrap break-words rounded-inner border border-line bg-plane p-3`}
        >
          {answer.text}
        </pre>
      )}
    </div>
  );
}
