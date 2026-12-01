// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import ResultRows from "./ResultRows";
import { ADD_LINES, addLine, type AddCode } from "../utils/switchCopy";
import type { SwitchReply } from "../types/engineContext";
import type { AddEngine, AddOutcome, NewServer } from "../types/newServer";

/**
 * The result rows (docs/plans/2026-12-01-add-server-redesign.md, 7.3 states 7 and 8): a row for each engine that was
 * ticked, "Added" only for a write that has a receipt, "Not added" with its reason and Try again for a refusal, an
 * Undo on an added row, and "Removed" and nothing more after it.
 */

afterEach(cleanup);

const SERVER: NewServer = { name: "context7", launch: { kind: "command", command: "npx", args: ["-y", "@upstash/context7-mcp"] }, env: [], headers: [] };
const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
  { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli" },
  { id: "antigravity-cli", name: "Antigravity CLI", engineKey: "antigravity" },
];
// The wire type ties a missing receipt to `undoable: false`; the tests also need the two apart.
const reply = (r: string | null, undoable = true) => ({ context: {} as SwitchReply["context"], receipt_id: r, undoable }) as SwitchReply;
const added = (e: AddEngine): AddOutcome => ({ status: "added", engineId: e.id, engineName: e.name, reply: reply(`r-${e.id}`) });
const refused = (e: AddEngine, code: string): AddOutcome => ({ status: "refused", engineId: e.id, engineName: e.name, code });

function renderRows(over: Partial<React.ComponentProps<typeof ResultRows>> = {}) {
  const handlers = { onUndo: vi.fn(), onRetry: vi.fn(), onDone: vi.fn() };
  const view = render(
    <ResultRows
      server={SERVER}
      engines={ENGINES}
      outcomes={[added(ENGINES[0]), added(ENGINES[1]), added(ENGINES[2]), refused(ENGINES[3], "unparseable")]}
      adding={false}
      removed={new Set()}
      undoing={new Set()}
      undoRefused={{}}
      inRepository={false}
      {...handlers}
      {...over}
    />,
  );
  return { ...handlers, view };
}
const row = (name: string) => screen.getByText(name).closest("[data-row]") as HTMLElement;

describe("ResultRows, state 7", () => {
  it("names the server and its whole launch line, then one row per engine with its status", () => {
    renderRows();
    expect(screen.getByText("context7")).toBeTruthy();
    expect(screen.getByText("npx -y @upstash/context7-mcp").className).toMatch(/break-all/);
    expect(screen.getByText("Result")).toBeTruthy();
    for (const name of ["Claude Code", "Codex", "Gemini CLI"]) {
      expect(within(row(name)).getByText("Added")).toBeTruthy();
      expect(within(row(name)).getByRole("button", { name: "Undo" })).toBeTruthy();
    }
    expect(within(row("Antigravity CLI")).getByText("Not added")).toBeTruthy();
    expect(within(row("Antigravity CLI")).getByRole("button", { name: "Try again" })).toBeTruthy();
    expect(within(row("Antigravity CLI")).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("gives the refusal's reason from the add table, the line the row before Add showed", () => {
    renderRows();
    expect(screen.getByText(addLine("unparseable", { engine: "Antigravity CLI", server: "context7" }))).toBeTruthy();
    cleanup();
    renderRows({ inRepository: true });
    expect(screen.getByText(addLine("unparseable", { engine: "Antigravity CLI", server: "context7", inRepository: true }))).toBeTruthy();
  });

  it("says what was added and what was left alone", () => {
    renderRows();
    expect(screen.getByText("Added to Claude Code, Codex and Gemini CLI. Nothing was changed in Antigravity CLI.")).toBeTruthy();
    cleanup();
    renderRows({ outcomes: ENGINES.map((e) => refused(e, "write_failed")) });
    expect(screen.getByText("Nothing was changed in Claude Code, Codex, Gemini CLI and Antigravity CLI.")).toBeTruthy();
  });

  it("every code an add can refuse with reads Not added, never Added, and shows its line", () => {
    for (const code of Object.keys(ADD_LINES) as AddCode[]) {
      renderRows({ engines: ENGINES.slice(0, 1), outcomes: [refused(ENGINES[0], code)] });
      // A write that ran but could not be read back is "Not confirmed"; every other refusal wrote nothing.
      expect(screen.getByText(code === "not_verified" ? "Not confirmed" : "Not added"), code).toBeTruthy();
      expect(screen.queryByText("Added"), code).toBeNull();
      expect(screen.getByText(addLine(code, { engine: "Claude Code", server: "context7" })), code).toBeTruthy();
      cleanup();
    }
  });

  it("a code the add table does not know still reads Not added, with a line that quotes nothing", () => {
    renderRows({ engines: ENGINES.slice(0, 1), outcomes: [refused(ENGINES[0], "some_new_code")] });
    expect(screen.getByText("Not added")).toBeTruthy();
    expect(document.body.textContent).not.toContain("some_new_code");
  });
});

describe("ResultRows, a write that could not be read back", () => {
  const unconfirmed = (e: AddEngine) => refused(e, "not_verified");

  it("is Not confirmed, has no Nothing-was-changed sentence, and keeps Try again", () => {
    renderRows({ engines: ENGINES.slice(0, 1), outcomes: [unconfirmed(ENGINES[0])] });
    expect(within(row("Claude Code")).getByText("Not confirmed")).toBeTruthy();
    expect(within(row("Claude Code")).queryByText("Not added")).toBeNull();
    expect(screen.getByText(addLine("not_verified", { engine: "Claude Code", server: "context7" }))).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Nothing was changed/);
    expect(within(row("Claude Code")).getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("in a mix, names only the engines that wrote nothing", () => {
    renderRows({
      outcomes: [added(ENGINES[0]), unconfirmed(ENGINES[1]), refused(ENGINES[2], "already_there"), refused(ENGINES[3], "changed_since_read")],
    });
    expect(screen.getByText("Added to Claude Code. Nothing was changed in Gemini CLI and Antigravity CLI.")).toBeTruthy();
    expect(within(row("Codex")).getByText("Not confirmed")).toBeTruthy();
  });

  it("with nothing added and only unconfirmed rows, has no caption to say", () => {
    renderRows({ engines: ENGINES.slice(0, 2), outcomes: [unconfirmed(ENGINES[0]), unconfirmed(ENGINES[1])] });
    expect(screen.queryByText(/^Added to|^Nothing was changed/)).toBeNull();
  });

  it("a code the add table does not know is not claimed to have written nothing", () => {
    renderRows({ engines: ENGINES.slice(0, 2), outcomes: [added(ENGINES[0]), refused(ENGINES[1], "some_new_code")] });
    expect(screen.getByText("Added to Claude Code.")).toBeTruthy();
  });
});

describe("ResultRows, the buttons", () => {
  it("Undo, Try again and Done report the engine and the press", () => {
    const { onUndo, onRetry, onDone } = renderRows();
    fireEvent.click(within(row("Codex")).getByRole("button", { name: "Undo" }));
    expect(onUndo).toHaveBeenCalledWith("codex");
    fireEvent.click(within(row("Antigravity CLI")).getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalledWith("antigravity-cli");
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(onDone).toHaveBeenCalledTimes(1);
  });

  it("an added row with no receipt, or that cannot be undone, offers no Undo", () => {
    renderRows({
      engines: ENGINES.slice(0, 2),
      outcomes: [
        { status: "added", engineId: "claude-code", engineName: "Claude Code", reply: reply(null) },
        { status: "added", engineId: "codex", engineName: "Codex", reply: reply("r", false) },
      ],
    });
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    expect(screen.getAllByText("Added").length).toBeGreaterThan(0);
  });

  it("while a write or an Undo is in flight its buttons are off", () => {
    renderRows({ adding: true });
    for (const b of screen.getAllByRole("button")) expect((b as HTMLButtonElement).disabled).toBe(true);
    cleanup();
    renderRows({ undoing: new Set(["codex"]) });
    expect((within(row("Codex")).getByRole("button", { name: "Undo" }) as HTMLButtonElement).disabled).toBe(true);
    expect((within(row("Claude Code")).getByRole("button", { name: "Undo" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("an engine still being written shows that, with no buttons", () => {
    renderRows({ adding: true, outcomes: [added(ENGINES[0])] });
    expect(within(row("Codex")).getByText("Adding…")).toBeTruthy();
    expect(within(row("Codex")).queryByRole("button")).toBeNull();
  });
});

describe("ResultRows, an engine that lists a user-scope server as disabled in an untrusted folder", () => {
  // The real engine id is the host's (`gemini`); the shared ENGINES table uses another spelling. A4 check 1, gemini 0.71.1.
  const GEMINI: AddEngine = { id: "gemini", name: "Gemini CLI", engineKey: "gemini_cli" };
  const NOTE = "Gemini CLI lists this server as disabled in a folder it doesn't trust.";

  it("an added Gemini row at user scope says so, and no other row does", () => {
    renderRows({ engines: [ENGINES[0], GEMINI], outcomes: [added(ENGINES[0]), added(GEMINI)] });
    expect(within(row("Gemini CLI")).getByText(NOTE)).toBeTruthy();
    expect(within(row("Claude Code")).queryByText(/disabled/)).toBeNull();
  });

  it("says nothing in a repository (the add needed trust) or when the add was refused", () => {
    renderRows({ engines: [GEMINI], outcomes: [added(GEMINI)], inRepository: true });
    expect(screen.queryByText(NOTE)).toBeNull();
    cleanup();
    renderRows({ engines: [GEMINI], outcomes: [refused(GEMINI, "write_failed")] });
    expect(screen.queryByText(NOTE)).toBeNull();
    cleanup();
    renderRows({ engines: [GEMINI], outcomes: [added(GEMINI)], removed: new Set(["gemini"]) });
    expect(screen.queryByText(NOTE)).toBeNull();
  });
});

describe("ResultRows, after Undo", () => {
  it("a removed row reads Removed and has no button", () => {
    renderRows({ removed: new Set(["codex"]) });
    expect(within(row("Codex")).getByText("Removed")).toBeTruthy();
    expect(within(row("Codex")).queryByRole("button")).toBeNull();
    expect(screen.getByText("Added to Claude Code and Gemini CLI. Nothing was changed in Antigravity CLI.")).toBeTruthy();
  });

  it("a refused Undo keeps the row Added and says why under it, only then", () => {
    renderRows({ undoRefused: { codex: "not_undoable" } });
    expect(within(row("Codex")).getByText("Added")).toBeTruthy();
    expect(within(row("Codex")).getByText(addLine("not_undoable", { engine: "Codex", server: "context7" }))).toBeTruthy();
    expect(within(row("Claude Code")).queryByText(addLine("not_undoable", { engine: "Claude Code", server: "context7" }))).toBeNull();
  });
});

describe("ResultRows, the launch it names", () => {
  it("draws a character that cannot be seen as its code point here too", () => {
    const server: NewServer = { ...SERVER, launch: { kind: "command", command: "npx", args: ["-y", "\u202egpj.exe", ""] } };
    renderRows({ server });
    expect(document.querySelector("code")?.textContent).toBe('npx -y ‹U+202E›gpj.exe ""');
    expect(document.body.textContent).not.toContain("\u202e");
  });
});

describe("ResultRows, reading it", () => {
  it("takes focus when it appears, and announces its caption politely", () => {
    renderRows();
    const region = screen.getByRole("region", { name: "Result" });
    expect(document.activeElement).toBe(region);
    const caption = screen.getByText(/^Added to /);
    expect(caption.closest("[aria-live]")?.getAttribute("aria-live")).toBe("polite");
  });

  it("draws no link", () => {
    const { view } = renderRows();
    expect(view.container.querySelector("a")).toBeNull();
  });
});
