import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import DisclosureBanner from "../DisclosureBanner";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { miniBtnClass } from "../miniButton";
import { captionClass, monoLabelClass } from "../typeRoles";
import { liveAiKeysApi } from "../../utils/aiKeysClient";
import type { PermissionRow, PermissionState } from "../../types/usage";
import { AI_KEYS_SECTION, type SettingsSectionProps } from "./types";

const POLL_MS = 2_000;
const POLL_FOR_MS = 30_000;

const STATE_TEXT: Record<PermissionState, string> = {
  reading: "Reading",
  turned_off: "Turned off",
  blocked_by_macos: "Blocked by macOS",
  blocked: "Blocked",
  not_readable: "Not readable",
  allowed: "Allowed",
  not_checked_yet: "Not checked yet",
  nothing_to_read: "Nothing to read",
};

const BANNER_STATES: PermissionState[] = ["blocked_by_macos", "blocked", "not_readable"];

type Action = { label: string; run: () => void } | null;

function Control({ text, action }: { text: string | null; action: Action }) {
  return (
    <div className="flex items-center gap-2.5">
      {text && <span className={captionClass}>{text}</span>}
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
  usageNoticeDue,
  scannedAt,
  onSection,
}: SettingsSectionProps) {
  const [report, setReport] = useState<PermissionRow[]>([]);
  const [keySaved, setKeySaved] = useState<boolean | null>(null);

  // Asked on mount, when counting changes, when the notice is answered, when a scan finishes
  // and when the window regains focus; while counting is on and a row has no state yet, also
  // every 2 s for 30 s after any of those but focus.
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
  }, [usageCounting, usageNoticeDue, scannedAt]);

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
        <Control text={row?.state ? STATE_TEXT[row.state] : null} action={actionFor(row)} />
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
            text={keySaved === null ? null : keySaved ? "Key saved" : "No saved key found"}
            action={keySaved === false ? { label: "Open AI keys", run: () => onSection(AI_KEYS_SECTION) } : null}
          />
        </SettingsRow>
      </SettingsGroup>
    </SettingsSection>
  );
}
