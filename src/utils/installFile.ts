import { invoke } from "@tauri-apps/api/core";
import type { ReadInstallFile } from "../components/SkillInstallCard";
import type { InstallFileText } from "../types/mcpProposals";

/** `read_install_file` (docs/ipc.md entry 71): one file of a waiting install, which the card shows. A rejected call is a code. */
export const readInstallFile: ReadInstallFile = (proposalId, path, full) =>
  invoke<InstallFileText>("read_install_file", { proposalId, path, full });
