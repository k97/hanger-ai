// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import AddServerScreen, { type AddScreenApi } from "./AddServerScreen";
import type { RegistryApi } from "./RegistrySearch";
import { copyPreviewLine, copyValuesLine } from "../utils/switchCopy";
import { copySourceLine, copyingLine } from "../utils/addScreenCopy";
import { serialiseServer } from "../utils/pasteServer";
import type { SwitchReply } from "../types/engineContext";
import type { AddEngine, EntryFill, NewServer, NewServerCheck } from "../types/newServer";

/**
 * "Copy to…" and the Registry fill (docs/plans/2026-12-01-add-server-redesign.md, 7.3 states 12 and 13): a copy has no
 * paste box, the card starts from the server being copied, the judge and the write carry its registration key, and a
 * Registry listing lands in the box as the text of the server it names.
 */

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
];
const reply = (id: string): SwitchReply => ({ context: {} as SwitchReply["context"], receipt_id: `r-${id}`, undoable: true });
const ALL_OK: NewServerCheck = { fields: [], findings: [], engines: ENGINES.map((e) => ({ engine_id: e.id, take: { kind: "ok" }, note: null })) };
const SERVER: NewServer = { name: "alpha", launch: { kind: "command", command: "npx", args: ["-y", "alpha"] }, env: [{ key: "A_KEY", var: "A_KEY" }], headers: [] };
const ENTRY: EntryFill = { server: SERVER, literal_keys: ["LOG_LEVEL"] };

afterEach(cleanup);

function setup(over: Partial<React.ComponentProps<typeof AddServerScreen>> = {}, check: AddScreenApi["check"] = async () => ALL_OK) {
  const api = { check: vi.fn(check), add: vi.fn(async (id: string, ..._rest: unknown[]) => reply(id)), undo: vi.fn() } satisfies AddScreenApi;
  const onAdded = vi.fn();
  render(<AddServerScreen engines={ENGINES} api={api} onAdded={onAdded} onCancel={vi.fn()} copy={{ key: "k-1", name: "alpha", entry: ENTRY }} {...over} />);
  return { api, onAdded };
}

describe("12 Copy to…", () => {
  it("has no paste box, names what is copied, and starts the card from that server", async () => {
    setup();
    expect(screen.queryByLabelText("Paste a command, URL or JSON")).toBeNull();
    expect(screen.queryByText("Search the MCP Registry")).toBeNull();
    expect(screen.getByText(copyingLine("alpha"))).toBeTruthy();
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("alpha");
    expect((screen.getByLabelText("Variable") as HTMLInputElement).value).toBe("A_KEY");
    expect(screen.queryByText(/^Hanger read/)).toBeNull();
    expect(screen.queryByText("Save in")).toBeNull();
  });

  it("asks the judge with the registration key, says what it copies and which values it carries, and the button says Copy", async () => {
    const { api } = setup();
    expect(await screen.findByText(copyPreviewLine({ server: "alpha", engine: "Claude Code and Codex" }))).toBeTruthy();
    expect(screen.getByText(copyValuesLine(["LOG_LEVEL"]))).toBeTruthy();
    expect(api.check).toHaveBeenCalledWith(SERVER, undefined, "k-1");
    expect(screen.queryByRole("button", { name: "Add" })).toBeNull();
    expect((screen.getByRole("button", { name: "Copy" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("says nothing about values when the source carries none", async () => {
    setup({ copy: { key: "k-1", name: "alpha", entry: { server: SERVER, literal_keys: [] } } });
    await screen.findByText(copyPreviewLine({ server: "alpha", engine: "Claude Code and Codex" }));
    expect(screen.queryByText(/Also carries/)).toBeNull();
  });

  it("writes with the registration key and announces a copy from the copy source", async () => {
    const { api, onAdded } = setup();
    await screen.findByText(copyPreviewLine({ server: "alpha", engine: "Claude Code and Codex" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(api.add.mock.calls[0][3]).toBe("k-1");
    expect(onAdded.mock.calls[0][0]).toMatchObject({ kind: "copied", source: "copy", serverName: "alpha" });
  });

  it("a source that cannot be read says so of the server being copied, not of an engine", async () => {
    setup({}, async () => Promise.reject("unparseable"));
    const line = await screen.findByText(copySourceLine("unparseable"));
    expect(line).toBeTruthy();
    expect(copySourceLine("unparseable")).toMatch(/server being copied/);
    expect(screen.getByRole("button", { name: "Copy" })).toHaveProperty("disabled", true);
  });
});

describe("a Gemini row at Global, before the button is pressed (A4 review F1)", () => {
  it("shows the untrusted-folder line under its tick, and the button stays on", async () => {
    const engines: AddEngine[] = [...ENGINES, { id: "gemini", name: "Gemini CLI", engineKey: "gemini_cli" }];
    const verdict: NewServerCheck = { ...ALL_OK, engines: engines.map((e) => ({ engine_id: e.id, take: { kind: "ok" }, note: null })) };
    const { api } = setup({ engines }, async () => verdict);
    expect(await screen.findByText("Gemini CLI lists this server as disabled in a folder it doesn't trust.")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Copy" }) as HTMLButtonElement).disabled).toBe(false);
    expect(api.add).not.toHaveBeenCalled();
  });
});

describe("copySourceLine", () => {
  it("names the source for the two codes that name an engine elsewhere, and reads the add table for the rest", () => {
    expect(copySourceLine("no_entry_write")).toMatch(/where this one is declared/);
    for (const code of ["unparseable", "no_entry_write", "secret_in_entry", "not_found", "read_only"]) {
      expect(copySourceLine(code), code).not.toMatch(/\{|undefined/);
      expect(copySourceLine(code), code).not.toMatch(/Hanger couldn't read ['’]s config/);
    }
    expect(copySourceLine("secret_in_entry")).toMatch(/secret/);
  });
});

describe("13 the Registry fills the box", () => {
  const registered: NewServer = { name: "weather", launch: { kind: "command", command: "npx", args: ["-y", "@acme/forecast"] }, env: [], headers: [] };
  const registryApi: RegistryApi = {
    search: async () => ({
      results: [{ registry_name: "io.acme/weather", version: "1.0.0", description: "w", repository_url: null, published_at: null, kind: "npm", refused: null }],
      next_cursor: null,
    }),
    entry: async () => registered,
  };

  it("writes the server's text into the box, reads it like a paste, and counts the add as from the Registry", async () => {
    const { api, onAdded } = setup({ copy: undefined, registryApi });
    fireEvent.click(screen.getByRole("button", { name: "Search the MCP Registry" }));
    const search = screen.getByRole("searchbox");
    fireEvent.change(search, { target: { value: "weather" } });
    fireEvent.submit(search.closest("form")!);
    // The screen's own Add is on the page too: the Registry's button is the one in the listing's row.
    const listing = (await screen.findByText("io.acme/weather")).closest("li") as HTMLElement;
    fireEvent.click(within(listing).getByRole("button", { name: /^(Add|Use)$/ }));
    const box = (await screen.findByLabelText("Paste a command, URL or JSON")) as HTMLTextAreaElement;
    await vi.waitFor(() => expect(box.value).toBe(serialiseServer(registered)));
    expect((await screen.findByLabelText("Name") as HTMLInputElement).value).toBe("weather");
    await screen.findByText("Adds to Claude Code and Codex.");
    expect(api.check).toHaveBeenCalledWith(registered, undefined, undefined);
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(onAdded.mock.calls[0][0].source).toBe("registry");
  });

  it("text the person writes after a fill is no longer the Registry's", async () => {
    const { onAdded } = setup({ copy: undefined, registryApi });
    fireEvent.click(screen.getByRole("button", { name: "Search the MCP Registry" }));
    const search = screen.getByRole("searchbox");
    fireEvent.change(search, { target: { value: "weather" } });
    fireEvent.submit(search.closest("form")!);
    const listing = (await screen.findByText("io.acme/weather")).closest("li") as HTMLElement;
    fireEvent.click(within(listing).getByRole("button", { name: /^(Add|Use)$/ }));
    const box = (await screen.findByLabelText("Paste a command, URL or JSON")) as HTMLTextAreaElement;
    await vi.waitFor(() => expect(box.value).not.toBe(""));
    fireEvent.paste(box, { clipboardData: { getData: () => "npx -y @upstash/context7-mcp" } });
    fireEvent.change(box, { target: { value: "npx -y @upstash/context7-mcp" } });
    await screen.findByText("Adds to Claude Code and Codex.");
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(onAdded.mock.calls[0][0].source).toBe("command");
  });
});
