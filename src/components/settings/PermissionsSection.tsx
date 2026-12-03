import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import DisclosureBanner from "../DisclosureBanner";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { miniBtnClass } from "../miniButton";
import { monoLabelClass } from "../typeRoles";
import { CheckIcon, ClockIcon, ExclamationTriangleIcon, MinusCircleIcon } from "../icons";
import { liveAiKeysApi } from "../../utils/aiKeysClient";
import type { PermissionRow, PermissionState } from "../../types/usage";
import { useUsageProgress } from "../../hooks/useUsage";
import { AI_KEYS_SECTION, type SettingsSectionProps } from "./types";

const POLL_MS = 2_000;
const POLL_FOR_MS = 30_000;

// 11px medium, the type scale's badge size (DESIGN.md §2); typeRoles.ts has no badge role yet.
const pillClass = "inline-flex items-center gap-1 h-[22px] px-2 rounded-pill text-micro font-medium whitespace-nowrap";
const SUCCESS = { tone: "bg-success-tint text-success-text-on-tint", Icon: CheckIcon };
const WARNING = { tone: "bg-warning-tint text-warning-text-on-tint", Icon: ExclamationTriangleIcon };
const WAITING = { tone: "bg-plane-2 text-ink-2", Icon: ClockIcon };
const NEUTRAL = { tone: "bg-plane-2 text-ink-2", Icon: MinusCircleIcon };
type Pill = { text: string } & typeof SUCCESS;

// Colours and icons: docs/plans/2026-12-03-usage-slice1-decisions-3.md, "Pill colours".
const STATE_PILL: Record<PermissionState, Pill> = {
  reading: { text: "Allowed", ...SUCCESS },
  turned_off: { text: "Turned off", ...NEUTRAL },
  blocked_by_macos: { text: "Blocked by macOS", ...WARNING },
  blocked: { text: "Blocked", ...WARNING },
  not_readable: { text: "Not readable", ...WARNING },
  allowed: { text: "Allowed", ...SUCCESS },
  not_checked_yet: { text: "Not checked yet", ...WAITING },
  nothing_to_read: { text: "Nothing to read", ...NEUTRAL },
};
const KEY_SAVED: Pill = { text: "Key saved", ...SUCCESS };
const NO_KEY: Pill = { text: "No saved key found", ...NEUTRAL };

const BANNER_STATES: PermissionState[] = ["blocked_by_macos", "blocked", "not_readable"];

type Action = { label: string; run: () => void } | null;

function Control({ pill, action }: { pill: Pill | null; action: Action }) {
  return (
    <div className="flex items-center gap-2.5">
      {pill && (
        <span className={`${pillClass} ${pill.tone}`}>
          <pill.Icon size={12} aria-hidden="true" />
          {pill.text}
        </span>
      )}
      {action && (
        <button type="button" className={miniBtnClass} onClick={action.run}>
          {action.label}
        </button>
      )}
    </div>
  );
}

/** What Hanger reads and what is blocked. Every state is the backend's; a row with none says
 *  nothing. The paths drawn here go to no analytics, and the section sends no event. */
export default function PermissionsSection({
  usageCounting,
  onUsageCounting,
  scannedAt,
  onSection,
}: SettingsSectionProps) {
  const [report, setReport] = useState<PermissionRow[]>([]);
  const [keySaved, setKeySaved] = useState<boolean | null>(null);

  const askAgain = useRef(() => {});

  // Asked on mount, when counting changes, when a scan finishes and when the window regains
  // focus; while counting is on and a row has no state yet, also every 2 s for 30 s after any
  // of those but focus.
  useEffect(() => {
    let live = true;
    let latest: PermissionRow[] = [];
    const read = () => {
      invoke<PermissionRow[] | null>("get_permission_report")
        .then((rows) => {
          if (live && rows) setReport((latest = rows));
        })
        .catch(() => {});
    };
    askAgain.current = read;
    read();
    window.addEventListener("focus", read);
    const until = Date.now() + POLL_FOR_MS;
    const poll = usageCounting
      ? window.setInterval(() => {
          if (Date.now() > until) window.clearInterval(poll);
          else if (latest.some((r) => r.state === null)) read();
        }, POLL_MS)
      : undefined;
    return () => {
      live = false;
      window.removeEventListener("focus", read);
      window.clearInterval(poll);
    };
  }, [usageCounting, scannedAt]);

  // A first read can outlast that polling and leave the session files row blank: asked once more when a read's
  // progress ends.
  const reading = typeof useUsageProgress()?.percent === "number";
  const wasReading = useRef(false);
  useEffect(() => {
    if (wasReading.current && !reading) askAgain.current();
    wasReading.current = reading;
  }, [reading]);

  // Once per mount: each call starts an interactive login shell. A failed or unreadable
  // reply leaves the row without a state, never "No saved key found".
  useEffect(() => {
    let live = true;
    liveAiKeysApi
      .status()
      .then((status) => {
        if (live && status) setKeySaved(Object.values(status).includes("keychain"));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);

  const actionFor = (row: PermissionRow | undefined): Action => {
    switch (row?.state) {
      case "turned_off":
        return { label: "Turn on", run: () => onUsageCounting(true) };
      case "blocked_by_macos":
      case "blocked":
        return { label: "System Settings", run: () => void invoke("open_privacy_settings").catch(() => {}) };
      case "not_readable": {
        const path = row.reveal;
        // A path outside home arrives with nothing to reveal.
        return path ? { label: "Reveal", run: () => void revealItemInDir(path).catch(() => {}) } : null;
      }
      default:
        return null;
    }
  };

  const reportRow = (id: PermissionRow["id"], label: string, description: string) => {
    const row = report.find((r) => r.id === id);
    return (
      <SettingsRow label={label} description={description}>
        <Control pill={row?.state ? STATE_PILL[row.state] : null} action={actionFor(row)} />
      </SettingsRow>
    );
  };

  const troubled = report.filter((r) => r.state && BANNER_STATES.includes(r.state));
  const troubledPaths = troubled.flatMap((r) => r.paths);

  return (
    <SettingsSection title="Permissions">
      {troubled.length > 0 && (
        <DisclosureBanner variant="warning" wrap summary="Hanger could not read some of these.">
          {troubledPaths.length > 0 && (
            <ul className="flex flex-col gap-1">
              {troubledPaths.map((path, i) => (
                <li key={i} className={`break-all ${monoLabelClass}`}>
                  {path}
                </li>
              ))}
            </ul>
          )}
        </DisclosureBanner>
      )}

      <SettingsGroup title="From your engines">
        {reportRow("sessions", "Session files", "Counts which skills, MCP servers and subagents are called.")}
        {reportRow("engines", "Engine folders", "Skills, rules, subagents and MCP server configs.")}
      </SettingsGroup>
      <SettingsGroup title="Only if you use them" footer="Hanger does not ask for Full Disk Access.">
        {reportRow("repositories", "Repositories in protected folders", "Documents, Desktop and Downloads.")}
        <SettingsRow label="Keychain" description="Keys for Ask.">
          <Control
            pill={keySaved === null ? null : keySaved ? KEY_SAVED : NO_KEY}
            action={keySaved === false ? { label: "Open AI keys", run: () => onSection(AI_KEYS_SECTION) } : null}
          />
        </SettingsRow>
      </SettingsGroup>
    </SettingsSection>
  );
}
