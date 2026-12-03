// Replies of the usage commands (`usage::store`, `usage::permissions`).
export interface UsageState {
  counting: boolean;
  notice_due: boolean;
}

export type PermissionState =
  | "reading"
  | "turned_off"
  | "blocked_by_macos"
  | "blocked"
  | "not_readable"
  | "allowed"
  | "not_checked_yet"
  | "nothing_to_read";

export interface PermissionRow {
  id: "sessions" | "engines" | "repositories";
  state: PermissionState | null;
  paths: string[];
  reveal: string | null;
}
