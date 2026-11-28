// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { busyKeyOf, useMcpSwitch } from "./useMcpSwitch";
import { failureLine } from "../utils/switchCopy";
import type { EngineContext, SwitchFailure, SwitchReply } from "../types/engineContext";
import type { PlannedSwitch, ProfileLoad } from "../types/profiles";

/**
 * The one place a server is switched: what the notice says, when the app is
 * told to rescan, and how Undo finds its receipt.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

/** `docs/ipc.md` entry 15's example, after `alpha` was switched off. */
const CONTEXT: EngineContext = {
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [
    {
      key: "/Users/demo/.codex/config.toml:alpha",
      name: "alpha",
      tier: "global",
      config_path: "~/.codex/config.toml",
      state: "off",
      read_only: null,
      estimated_tokens: 120,
      tool_count: 4,
    },
  ],
  on_count: 0,
  off_count: 1,
  measured_on_count: 0,
  on_tokens_measured: 0,
};

const done = (receipt: string): SwitchReply => ({ context: CONTEXT, receipt_id: receipt, undoable: true });
const unchanged: SwitchReply = { context: CONTEXT, receipt_id: null, undoable: false };

const ALPHA_OFF = {
  engineId: "codex",
  engineName: "Codex",
  key: "/Users/demo/.codex/config.toml:alpha",
  serverName: "alpha",
  file: "~/.codex/config.toml",
  enabled: false,
};

const FAILURES: SwitchFailure[] = [
  "not_found",
  "wrong_engine",
  "read_only",
  "unparseable",
  "changed_since_read",
  "write_failed",
  "not_verified",
  "would_not_come_back",
  "cli_not_found",
  "cli_failed",
  "already_there",
  "not_undoable",
  "name_refused",
];

function setup() {
  const onChanged = vi.fn();
  const hook = renderHook(() => useMcpSwitch({ onChanged }));
  return { onChanged, result: hook.result };
}

describe("useMcpSwitch", () => {
  beforeEach(() => invoke.mockReset());

  it("starts with no notice and nothing in flight", () => {
    const { result } = setup();
    expect(result.current.notice).toBeNull();
    expect(result.current.busyKeys.size).toBe(0);
  });

  it("a switch says what happened, keeps the receipt, returns the reply's context, and asks for one rescan", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result, onChanged } = setup();

    let returned: EngineContext | null = null;
    await act(async () => {
      returned = await result.current.switchServer(ALPHA_OFF);
    });

    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("set_mcp_server_enabled", {
      engineId: "codex",
      key: "/Users/demo/.codex/config.toml:alpha",
      enabled: false,
    });
    expect(result.current.notice).toEqual({
      kind: "done",
      line: "alpha is off for Codex.",
      receiptEngineId: "codex",
      receiptId: "file:r1",
      undoable: true,
      pending: false,
    });
    expect(returned).toBe(CONTEXT);
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(result.current.busyKeys.size).toBe(0);
  });

  it("a project switch sends project, says in this repository, and its Undo sends project too", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer({ ...ALPHA_OFF, project: "/r" });
    });
    expect(invoke).toHaveBeenLastCalledWith("set_mcp_server_enabled", {
      engineId: "codex",
      key: "/Users/demo/.codex/config.toml:alpha",
      enabled: false,
      project: "/r",
    });
    expect(result.current.notice).toMatchObject({ line: "alpha is off for Codex in this repository." });

    invoke.mockResolvedValueOnce(done("file:r2"));
    await act(async () => {
      await result.current.undo();
    });
    expect(invoke).toHaveBeenLastCalledWith("undo_mcp_switch", {
      engineId: "codex",
      receiptId: "file:r1",
      project: "/r",
    });
    expect(result.current.notice).toMatchObject({ line: "alpha is back on for Codex in this repository." });
  });

  it("without a project, neither call has a project key", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    invoke.mockResolvedValueOnce(done("file:r2"));
    await act(async () => {
      await result.current.undo();
    });
    expect(Object.keys(invoke.mock.calls[0][1] as object).sort()).toEqual(["enabled", "engineId", "key"]);
    expect(Object.keys(invoke.mock.calls[1][1] as object).sort()).toEqual(["engineId", "receiptId"]);
  });

  it("switching on says so", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer({ ...ALPHA_OFF, enabled: true });
    });
    expect(result.current.notice).toMatchObject({ kind: "done", line: "alpha is on for Codex." });
  });

  it("a server already as asked sets no notice and asks for no rescan", async () => {
    invoke.mockResolvedValueOnce(unchanged);
    const { result, onChanged } = setup();
    let returned: EngineContext | null = null;
    await act(async () => {
      returned = await result.current.switchServer(ALPHA_OFF);
    });
    expect(result.current.notice).toBeNull();
    expect(onChanged).not.toHaveBeenCalled();
    expect(returned).toBe(CONTEXT);
  });

  it("each failure code becomes its line, returns null and asks for no rescan", async () => {
    const { result, onChanged } = setup();
    const names = { engine: "Codex", server: "alpha", file: "~/.codex/config.toml" };
    for (const code of FAILURES) {
      invoke.mockRejectedValueOnce(code);
      let returned: EngineContext | null | undefined;
      await act(async () => {
        returned = await result.current.switchServer(ALPHA_OFF);
      });
      expect(returned, code).toBeNull();
      expect(result.current.notice, code).toEqual({ kind: "failed", line: failureLine(code, names) });
    }
    // One literal, so a hook that passed the wrong names would still go red.
    invoke.mockRejectedValueOnce("changed_since_read");
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "~/.codex/config.toml changed while Hanger was working. Nothing was written. Try again.",
    });
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("a rejection that is no code gets the fallback, never the error's text", async () => {
    invoke.mockRejectedValueOnce(new Error("/Users/demo/.codex/config.toml: EACCES"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "Hanger couldn't make that change. Nothing was changed.",
    });
  });

  it("Undo sends the receipt's engine and id, says the server is back, and asks for a rescan", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });

    invoke.mockResolvedValueOnce(done("file:r2"));
    let returned: EngineContext | null = null;
    await act(async () => {
      returned = await result.current.undo();
    });

    expect(invoke).toHaveBeenLastCalledWith("undo_mcp_switch", { engineId: "codex", receiptId: "file:r1" });
    expect(result.current.notice).toEqual({
      kind: "done",
      line: "alpha is back on for Codex.",
      receiptEngineId: "codex",
      receiptId: "file:r2",
      undoable: true,
      pending: false,
    });
    expect(returned).toBe(CONTEXT);
    expect(onChanged).toHaveBeenCalledTimes(2);
  });

  it("an Undo can itself be undone, with the next receipt and the other direction", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    invoke.mockResolvedValueOnce(done("file:r2"));
    await act(async () => {
      await result.current.undo();
    });
    invoke.mockResolvedValueOnce(done("file:r3"));
    await act(async () => {
      await result.current.undo();
    });

    expect(invoke).toHaveBeenLastCalledWith("undo_mcp_switch", { engineId: "codex", receiptId: "file:r2" });
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "alpha is off for Codex again.",
      receiptId: "file:r3",
    });
  });

  it("an Undo that fails shows its line, keeps no Undo, and asks for no rescan", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    invoke.mockRejectedValueOnce("not_undoable");
    let returned: EngineContext | null | undefined;
    await act(async () => {
      returned = await result.current.undo();
    });
    expect(returned).toBeNull();
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "This can't be undone now. The file has changed since.",
    });
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("Undo is pending while it runs, and a second press sends nothing", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });

    let resolveUndo!: (r: SwitchReply) => void;
    invoke.mockReturnValueOnce(new Promise<SwitchReply>((r) => (resolveUndo = r)));
    let first!: Promise<EngineContext | null>;
    let second!: Promise<EngineContext | null>;
    act(() => {
      first = result.current.undo();
      second = result.current.undo();
    });
    expect(result.current.notice).toMatchObject({ kind: "done", pending: true });
    await act(async () => {
      resolveUndo(done("file:r2"));
      await first;
    });
    expect(await second).toBeNull();
    expect(invoke.mock.calls.filter(([cmd]) => cmd === "undo_mcp_switch")).toHaveLength(1);
  });

  it("Undo with nothing to undo sends nothing", async () => {
    const { result } = setup();
    await act(async () => {
      expect(await result.current.undo()).toBeNull();
    });
    expect(invoke).not.toHaveBeenCalled();
  });

  it("a double click sends one request, and the key is busy until it answers", async () => {
    let resolveSwitch!: (r: SwitchReply) => void;
    invoke.mockReturnValueOnce(new Promise<SwitchReply>((r) => (resolveSwitch = r)));
    const { result, onChanged } = setup();

    let first!: Promise<EngineContext | null>;
    let second!: Promise<EngineContext | null>;
    act(() => {
      first = result.current.switchServer(ALPHA_OFF);
      second = result.current.switchServer(ALPHA_OFF);
    });
    expect(result.current.busyKeys.has("codex\u0000/Users/demo/.codex/config.toml:alpha")).toBe(true);

    await act(async () => {
      resolveSwitch(done("file:r1"));
      await first;
    });
    expect(await second).toBeNull();
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(result.current.busyKeys.size).toBe(0);
  });

  it("the same key under another engine is not the same switch", async () => {
    invoke.mockResolvedValue(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await Promise.all([
        result.current.switchServer(ALPHA_OFF),
        result.current.switchServer({ ...ALPHA_OFF, engineId: "cursor", engineName: "Cursor" }),
      ]);
    });
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it("dismiss clears the notice", async () => {
    invoke.mockResolvedValueOnce(done("file:r1"));
    const { result } = setup();
    await act(async () => {
      await result.current.switchServer(ALPHA_OFF);
    });
    act(() => result.current.dismiss());
    expect(result.current.notice).toBeNull();
  });

  // Task 8 of docs/plans/2026-11-28-slice4-recent-profiles-plan.md. The replies
  // are `profiles::load` and `profiles::undo_load`'s real output (the
  // `Mixed` profile of src-tauri/tests/profiles_tests.rs, serialised by serde),
  // with the temp folder's paths shortened and `contexts` cut to one.
  describe("loading a preset", () => {
    const SKIPPED: ProfileLoad["skipped"] = [
      { engine_id: "codex", engine_name: "Codex", name: "ghost", reason: { kind: "not_declared" } },
      { engine_id: "opencode", engine_name: "OpenCode", name: "omega", reason: { kind: "read_only", reason: "engine_not_confirmed" } },
    ];
    const CHANGES: PlannedSwitch[] = [
      { engine_id: "codex", engine_name: "Codex", key: "/Users/demo/.codex/config.toml:alpha", name: "alpha", enabled: false },
      { engine_id: "gemini", engine_name: "Gemini CLI", key: "/Users/demo/.gemini/settings.json:gamma", name: "gamma", enabled: true },
      { engine_id: "antigravity", engine_name: "Antigravity CLI", key: "/Users/demo/.gemini/config/mcp_config.json:delta", name: "delta", enabled: false },
    ];
    const LOADED: ProfileLoad = {
      contexts: [CONTEXT],
      failed: null,
      landed: [
        { engine_id: "codex", engine_name: "Codex", name: "alpha", receipt_id: "file:ee7a3859-691c-45ab-96c6-113673dd6b98" },
        { engine_id: "gemini", engine_name: "Gemini CLI", name: "gamma", receipt_id: "file:c1125be2-94d4-4e0b-b959-f84552e184f0" },
        { engine_id: "antigravity", engine_name: "Antigravity CLI", name: "delta", receipt_id: "file:2d781fd0-b5e7-4693-b2a7-b4322c87e4ce" },
      ],
      landed_count: 3,
      load_id: "profile-load:u1",
      not_attempted_count: 0,
      skipped: SKIPPED,
      skipped_count: 2,
    };
    const UNDONE: ProfileLoad = {
      contexts: [CONTEXT],
      failed: null,
      landed: [
        { engine_id: "antigravity", engine_name: "Antigravity CLI", name: "delta", receipt_id: "file:10515b00-ee23-484d-8a2b-73b1072f6aef" },
        { engine_id: "gemini", engine_name: "Gemini CLI", name: "gamma", receipt_id: "file:98f8399e-21f1-4a1a-a863-5f81db89e881" },
        { engine_id: "codex", engine_name: "Codex", name: "alpha", receipt_id: "file:0b8a09d3-1245-4988-b78b-bdad7b9ba3be" },
      ],
      landed_count: 3,
      load_id: "profile-load:u2",
      not_attempted_count: 0,
      skipped: [],
      skipped_count: 0,
    };
    const PARTIAL: ProfileLoad = {
      contexts: [CONTEXT],
      failed: { code: "write_failed", engine_id: "gemini", engine_name: "Gemini CLI", name: "gamma" },
      landed: [{ engine_id: "codex", engine_name: "Codex", name: "alpha", receipt_id: "file:8c91c5e8-d2b6-4acf-ad82-47f20339e184" }],
      landed_count: 1,
      load_id: "profile-load:p1",
      not_attempted_count: 1,
      skipped: SKIPPED,
      skipped_count: 2,
    };
    const NOTHING: ProfileLoad = {
      contexts: [CONTEXT],
      failed: null,
      landed: [],
      landed_count: 0,
      load_id: null,
      not_attempted_count: 0,
      skipped: SKIPPED,
      skipped_count: 2,
    };
    const LOAD = { name: "Mixed", everythingElseOff: false, changes: CHANGES };
    const GEMINI_WRITE = failureLine("write_failed", { engine: "Gemini CLI", server: "gamma" });

    function setupWithContext() {
      const onChanged = vi.fn();
      const onContext = vi.fn();
      const hook = renderHook(() => useMcpSwitch({ onChanged, onContext }));
      return { onChanged, onContext, result: hook.result };
    }
    const commands = () => invoke.mock.calls.map((c) => c[0]);

    it("loading_a_profile_sets_one_notice_whose_undo_walks_it_back", async () => {
      invoke.mockResolvedValueOnce(LOADED);
      const { result, onChanged, onContext } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(invoke).toHaveBeenCalledWith("load_profile", { name: "Mixed", everythingElseOff: false });
      expect(onContext).toHaveBeenCalledWith(CONTEXT);
      expect(onChanged).toHaveBeenCalledTimes(1);
      expect(result.current.notice).toMatchObject({
        kind: "done",
        line: "Mixed is loaded.",
        receiptId: "profile-load:u1",
        undoable: true,
        pending: false,
      });

      invoke.mockResolvedValueOnce(UNDONE);
      await act(async () => {
        await result.current.undo();
      });
      expect(invoke.mock.calls.filter((c) => c[0] === "undo_profile_load")).toEqual([
        ["undo_profile_load", { loadId: "profile-load:u1" }],
      ]);
      expect(commands()).not.toContain("undo_mcp_switch");
      expect(result.current.notice).toMatchObject({ kind: "done", line: "Mixed is undone.", receiptId: "profile-load:u2", undoable: true });
      expect(onChanged).toHaveBeenCalledTimes(2);

      // Undo of the Undo loads the preset's changes again, by the Undo's own id.
      invoke.mockResolvedValueOnce({ ...LOADED, load_id: "profile-load:u3", skipped: [], skipped_count: 0 });
      await act(async () => {
        await result.current.undo();
      });
      expect(invoke).toHaveBeenLastCalledWith("undo_profile_load", { loadId: "profile-load:u2" });
      expect(result.current.notice).toMatchObject({ kind: "done", line: "Mixed is loaded.", receiptId: "profile-load:u3" });
    });

    it("holds the planned changes' busy keys while the load runs", async () => {
      let answer: (v: ProfileLoad) => void = () => {};
      invoke.mockReturnValueOnce(new Promise<ProfileLoad>((r) => (answer = r)));
      const { result } = setupWithContext();
      // Settled whatever happens: the file's beforeEach arrow returns the
      // mock, which vitest then calls as the test's teardown, so a reply
      // left pending would never let the test end.
      try {
        let pending: Promise<boolean> = Promise.resolve(false);
        await act(async () => {
          pending = result.current.loadProfile(LOAD);
        });
        expect(CHANGES.map((c) => result.current.busyKeys.has(busyKeyOf(c.engine_id, c.key)))).toEqual([true, true, true]);
        expect(result.current.busyKeys.size).toBe(3);
        // A switch of one of them waits.
        await act(async () => {
          await result.current.switchServer({ ...ALPHA_OFF, engineId: "codex", key: CHANGES[0].key });
        });
        expect(commands()).toEqual(["load_profile"]);
        await act(async () => {
          answer(LOADED);
          await pending;
        });
        expect(result.current.busyKeys.size).toBe(0);
      } finally {
        answer(LOADED);
      }
    });

    it("undoing_a_partial_load_takes_back_only_what_landed", async () => {
      invoke.mockResolvedValueOnce(PARTIAL);
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(result.current.notice).toMatchObject({
        kind: "done",
        line: `Mixed loaded in part. Hanger stopped at gamma for Gemini CLI. ${GEMINI_WRITE} 1 later change wasn't made. Undo takes back the ones that were.`,
        receiptId: "profile-load:p1",
        undoable: true,
      });
      invoke.mockResolvedValueOnce({ ...UNDONE, landed: [UNDONE.landed[2]], landed_count: 1, load_id: "profile-load:p2" });
      await act(async () => {
        await result.current.undo();
      });
      expect(invoke).toHaveBeenLastCalledWith("undo_profile_load", { loadId: "profile-load:p1" });
      expect(result.current.notice).toMatchObject({ line: "Mixed is undone." });
    });

    it("more than one change not made takes the plural", async () => {
      invoke.mockResolvedValueOnce({ ...PARTIAL, not_attempted_count: 2 });
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect((result.current.notice as { line: string }).line).toContain(" 2 later changes weren't made. ");
    });

    it("a_load_with_nothing_landed_offers_no_undo", async () => {
      invoke.mockResolvedValueOnce(NOTHING);
      const { result, onChanged } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(result.current.notice).toMatchObject({ kind: "done", line: "Mixed already matches. Nothing was changed.", undoable: false, receiptId: null });
      expect(onChanged).not.toHaveBeenCalled();
      await act(async () => {
        await result.current.undo();
      });
      expect(commands()).toEqual(["load_profile"]);
    });

    it("a load that failed at its first change says nothing was changed, with no Undo", async () => {
      invoke.mockResolvedValueOnce({ ...PARTIAL, landed: [], landed_count: 0, load_id: null, not_attempted_count: 2 });
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(result.current.notice).toEqual({
        kind: "failed",
        line: `Nothing was changed. Hanger stopped at gamma for Gemini CLI. ${GEMINI_WRITE}`,
      });
    });

    // The P4 addendum's ruling: the switches happened and each has its own
    // receipt in Recent changes, but there is no record for one Undo.
    it("a load whose record could not be written says so and offers no Undo", async () => {
      invoke.mockResolvedValueOnce({ ...LOADED, load_id: null });
      const { result, onChanged } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(result.current.notice).toMatchObject({
        kind: "done",
        line: "Mixed is loaded. Hanger made these changes but couldn't record the load, so there's no single Undo. Undo each one from Recent changes.",
        receiptId: null,
        undoable: false,
      });
      expect(onChanged).toHaveBeenCalledTimes(1);
      await act(async () => {
        await result.current.undo();
      });
      expect(commands()).toEqual(["load_profile"]);
    });

    // Known limits: a partly refused Undo is recovered by undoing that Undo's
    // own record first, so the notice offers its `load_id`.
    it("a partial Undo says where it stopped and offers its own load id as the next Undo", async () => {
      invoke.mockResolvedValueOnce(LOADED);
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      invoke.mockResolvedValueOnce({
        ...UNDONE,
        landed: [UNDONE.landed[0]],
        landed_count: 1,
        failed: { code: "changed_since_read", engine_id: "gemini", engine_name: "Gemini CLI", name: "gamma" },
        not_attempted_count: 1,
        load_id: "profile-load:half",
      });
      await act(async () => {
        await result.current.undo();
      });
      expect(result.current.notice).toMatchObject({
        kind: "done",
        line: `Mixed is partly undone. Hanger stopped at gamma for Gemini CLI. ${failureLine("changed_since_read", { engine: "Gemini CLI", server: "gamma" })}`,
        receiptId: "profile-load:half",
        undoable: true,
      });
      invoke.mockResolvedValueOnce(LOADED);
      await act(async () => {
        await result.current.undo();
      });
      expect(invoke).toHaveBeenLastCalledWith("undo_profile_load", { loadId: "profile-load:half" });
    });

    it("a refused load or Undo shows the preset error's line", async () => {
      invoke.mockRejectedValueOnce("not_found");
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      expect(result.current.notice).toEqual({ kind: "failed", line: "Hanger can't find that preset any more." });
      expect(result.current.busyKeys.size).toBe(0);

      invoke.mockResolvedValueOnce(LOADED);
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      invoke.mockRejectedValueOnce("not_found");
      await act(async () => {
        await result.current.undo();
      });
      expect(result.current.notice).toEqual({ kind: "failed", line: "Hanger can't find that load any more." });
    });

    it("an Undo of a load that took nothing back says so, not that the preset matches", async () => {
      invoke.mockResolvedValueOnce(LOADED);
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      invoke.mockResolvedValueOnce({ ...UNDONE, landed: [], landed_count: 0, load_id: null });
      await act(async () => {
        await result.current.undo();
      });
      expect(result.current.notice).toMatchObject({ kind: "done", line: "Nothing was left to take back.", undoable: false });
    });

    it("loadProfile says whether it started: not while a planned change's key is busy", async () => {
      let answer: (v: ProfileLoad) => void = () => {};
      invoke.mockReturnValueOnce(new Promise<ProfileLoad>((r) => (answer = r)));
      const { result } = setupWithContext();
      try {
        let first: Promise<boolean> = Promise.resolve(false);
        await act(async () => {
          first = result.current.loadProfile(LOAD);
        });
        let second: boolean | null = null;
        await act(async () => {
          second = await result.current.loadProfile(LOAD);
        });
        expect(second).toBe(false);
        expect(commands()).toEqual(["load_profile"]);
        let started: boolean | null = null;
        await act(async () => {
          answer(LOADED);
          started = await first;
        });
        expect(started).toBe(true);
      } finally {
        answer(LOADED);
      }
    });

    it("a switch after a load takes the Undo back from it", async () => {
      invoke.mockResolvedValueOnce(LOADED);
      const { result } = setupWithContext();
      await act(async () => {
        await result.current.loadProfile(LOAD);
      });
      invoke.mockResolvedValueOnce(done("file:r9"));
      await act(async () => {
        await result.current.switchServer(ALPHA_OFF);
      });
      invoke.mockResolvedValueOnce(done("file:r10"));
      await act(async () => {
        await result.current.undo();
      });
      expect(invoke).toHaveBeenLastCalledWith("undo_mcp_switch", { engineId: "codex", receiptId: "file:r9" });
    });
  });
});
