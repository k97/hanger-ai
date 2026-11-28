// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { useState } from "react";
import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import Flyout from "./Flyout";
import SwitchNotice from "./SwitchNotice";
import { Inventory } from "../App";
import { useMcpSwitch } from "../hooks/useMcpSwitch";
import type { ContextItem, EngineContext, SwitchReply } from "../types/engineContext";

/**
 * Remove and Copy to… on a server's "Registered in" rows, joined up: the row's
 * menu, Remove's inline confirm, the notice with its Undo, and what Copy to…
 * hands App. `McpServerDetail` draws what it is given; this covers what
 * `Flyout` and the one switch state send.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), revealItemInDir: vi.fn() }));

const CODEX = "/Users/x/.codex/config.toml:spades-audio";

const inventory: Inventory = {
  agents: [],
  skills: [],
  tools: [
    {
      id: CODEX,
      name: "spades-audio",
      command: "node",
      launch_display: "node /opt/spades/index.js",
      transport: "stdio",
      config_path: "/Users/x/.codex/config.toml",
      scope: { Global: { agent: "codex" } },
      owning_agent: "codex",
      drifted: false,
    },
  ] as never,
  rules: [],
  subagents: [],
  project_scans: [],
};

const item = (over: Partial<ContextItem>): ContextItem =>
  ({
    name: "spades-audio",
    key: CODEX,
    tier: "global",
    config_path: "~/.codex/config.toml",
    state: "on",
    read_only: null,
    estimated_tokens: null,
    tool_count: null,
    ...over,
  }) as ContextItem;

const codex = (items: ContextItem[]): EngineContext => ({
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false,
  can_add_servers: true, can_add_servers_in_project: false,
  items,
  on_count: items.length,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "remove_mcp_server") {
      return Promise.resolve({ context: codex([]), receipt_id: "r-rm", undoable: true } satisfies SwitchReply);
    }
    if (cmd === "undo_mcp_switch") {
      return Promise.resolve({ context: codex([item({})]), receipt_id: "r-redo", undoable: true } satisfies SwitchReply);
    }
    if (cmd === "mcp_cached_probe") {
      return Promise.resolve({ result: null, verifiedAt: null, fromCache: false, declined: false });
    }
    return Promise.resolve(null);
  });
});
afterEach(cleanup);

function Harness({
  onCopyServer,
  canAdd = true,
}: {
  onCopyServer?: (from: { key: string; name: string }) => void;
  canAdd?: boolean;
}) {
  const switcher = useMcpSwitch({ onChanged: () => {} });
  const [held, setHeld] = useState([{ ...codex([item({})]), can_add_servers: canAdd , can_add_servers_in_project: false}]);
  return (
    <>
      <Flyout
        onOpenConfig={() => {}}
        inventory={inventory}
        selectedAsset={{ name: "spades-audio", category: "Tools", path: "/Users/x/.codex/config.toml" } as never}
        mcpProcesses={[]}
        linkedProjects={[]}
        onRefresh={() => {}}
        switcher={switcher}
        engineContexts={held}
        onEngineContext={(next) => setHeld((prev) => prev.map((c) => (c.engine_id === next.engine_id ? next : c)))}
        onCopyServer={onCopyServer ?? (() => {})}
      />
      <SwitchNotice notice={switcher.notice} onUndo={() => void switcher.undo()} onDismiss={switcher.dismiss} />
    </>
  );
}

const openRowMenu = async () => {
  fireEvent.click(screen.getByRole("tab", { name: "Details" }));
  const row = await screen.findByTestId("registration-row");
  fireEvent.click(within(row).getByRole("button", { name: /more actions/i }));
  return row;
};

describe("Flyout: Remove and Copy to… on a registration row", () => {
  it("Remove asks inline first, sends remove_mcp_server, and the notice's Undo takes back that receipt", async () => {
    render(<Harness />);
    await openRowMenu();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));

    // Inline, in the row, and nothing sent yet.
    const row = screen.getByTestId("registration-row");
    expect(
      within(row).getByText("Remove spades-audio from Codex? Hanger keeps a copy first, so Undo can put it back.")
    ).toBeTruthy();
    expect(invoke.mock.calls.filter(([c]) => c === "remove_mcp_server")).toEqual([]);

    fireEvent.click(within(row).getByRole("button", { name: "Remove" }));
    await waitFor(() =>
      expect(invoke.mock.calls.filter(([c]) => c === "remove_mcp_server")).toEqual([
        ["remove_mcp_server", { engineId: "codex", key: CODEX }],
      ])
    );
    const notice = await screen.findByTestId("switch-notice");
    expect(notice.textContent).toContain("spades-audio is removed from Codex.");

    fireEvent.click(within(notice).getByRole("button", { name: "Undo" }));
    await waitFor(() =>
      expect(invoke.mock.calls.filter(([c]) => c === "undo_mcp_switch")).toEqual([
        ["undo_mcp_switch", { engineId: "codex", receiptId: "r-rm" }],
      ])
    );
    await waitFor(() => expect(screen.getByTestId("switch-notice").textContent).toContain("spades-audio is back in Codex."));
  });

  it("Cancel on the confirm sends nothing", async () => {
    render(<Harness />);
    await openRowMenu();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    fireEvent.click(within(screen.getByTestId("registration-row")).getByRole("button", { name: "Cancel" }));
    expect(invoke.mock.calls.filter(([c]) => c === "remove_mcp_server")).toEqual([]);
    expect(screen.queryByText(/Hanger keeps a copy first/)).toBeNull();
  });

  it("a refused Remove says why through the failure line", async () => {
    invoke.mockImplementation((cmd: string) =>
      cmd === "remove_mcp_server" ? Promise.reject("no_entry_write") : Promise.resolve(null)
    );
    render(<Harness />);
    await openRowMenu();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    fireEvent.click(within(screen.getByTestId("registration-row")).getByRole("button", { name: "Remove" }));
    const notice = await screen.findByTestId("switch-notice");
    expect(notice.textContent).toContain("Hanger can't add or remove Codex servers yet.");
  });

  it("Copy to… hands App the registration's key and the server's name", async () => {
    const onCopyServer = vi.fn();
    render(<Harness onCopyServer={onCopyServer} />);
    await openRowMenu();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Copy to…" }));
    expect(onCopyServer).toHaveBeenCalledWith({ key: CODEX, name: "spades-audio" });
  });

  it("offers Remove only for an engine Hanger can write to; Copy to… stays", async () => {
    render(<Harness canAdd={false} />);
    await openRowMenu();
    expect(await screen.findByRole("menuitem", { name: "Copy to…" })).toBeTruthy();
    expect(screen.queryByRole("menuitem", { name: "Remove" })).toBeNull();
  });
});
