// Mirrors `get_engine_status`'s reply (src-tauri/src/engine_status/status.rs).
// `src/__tests__/fixtures/engineStatusReply.json` is that reply as the producer printed it.

export type InstallMethod =
  | { kind: "native" }
  | { kind: "npm" }
  | { kind: "bun" }
  | { kind: "homebrew"; name: string }
  | { kind: "other" };

export type AuthState =
  | { state: "signed_in"; method: string | null }
  | { state: "signed_out" }
  | { state: "not_reported" };

export type SettingsHealth = "missing" | "ok" | "unreadable";

export interface SettingsFile {
  path: string;
  health: SettingsHealth;
  modified_ms: number | null;
}

export interface EngineStatus {
  engine_id: string;
  engine_name: string;
  installed: boolean;
  version: string | null;
  install_method: InstallMethod | null;
  channel: "latest" | "stable";
  latest: string | null;
  checked_at_ms: number | null;
  update_available: boolean;
  update_command: string | null;
  auth: AuthState;
  settings: SettingsFile[];
}

export interface EngineStatusReply {
  engines: EngineStatus[];
  checks_on: boolean;
}
