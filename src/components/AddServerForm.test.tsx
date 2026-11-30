// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import type { ConfigFinding, NewServer } from "../types/newServer";

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invokeMock(cmd, args),
}));

import AddServerForm, { type AddEngine } from "./AddServerForm";
import { readOnlyLine } from "../utils/switchCopy";

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
  { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli", refused: "no_entry_write" },
];

let findings: ConfigFinding[] = [];
let addResult: "ok" | string = "ok";

beforeEach(() => {
  findings = [];
  addResult = "ok";
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "check_mcp_server_entry") return findings;
    if (cmd === "add_mcp_server") {
      if (addResult === "ok") return { context: {}, receipt_id: "r1", undoable: true };
      throw addResult;
    }
    throw new Error(`unexpected ${cmd}`);
  });
});
afterEach(cleanup);

function renderForm(extra: Partial<React.ComponentProps<typeof AddServerForm>> = {}) {
  const onAdded = vi.fn();
  const onCancel = vi.fn();
  render(<AddServerForm engines={ENGINES} onAdded={onAdded} onCancel={onCancel} {...extra} />);
  return { onAdded, onCancel };
}

const type = (label: string | RegExp, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("AddServerForm", () => {
  it("says the engines could not be read only when that is why the list is empty", () => {
    const line = "Hanger couldn't read the engines.";
    const none = { engines: [] as AddEngine[] };
    const view = render(<AddServerForm {...none} enginesUnreadable onAdded={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.queryByText(line)).not.toBeNull();
    view.rerender(<AddServerForm {...none} onAdded={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.queryByText(line)).toBeNull();
    view.rerender(<AddServerForm engines={ENGINES} enginesUnreadable onAdded={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.queryByText(line)).toBeNull();
  });

  it("preselects an engine when the targets arrive after the form is open", () => {
    const view = render(<AddServerForm engines={[]} onAdded={vi.fn()} onCancel={vi.fn()} />);
    view.rerender(<AddServerForm engines={ENGINES} onAdded={vi.fn()} onCancel={vi.fn()} />);
    expect((screen.getByRole("radio", { name: "Claude Code" }) as HTMLInputElement).checked).toBe(true);
  });

  it("moves off an engine that is no longer offered", () => {
    const view = render(<AddServerForm engines={ENGINES} onAdded={vi.fn()} onCancel={vi.fn()} />);
    view.rerender(<AddServerForm engines={ENGINES.slice(1)} onAdded={vi.fn()} onCancel={vi.fn()} />);
    expect((screen.getByRole("radio", { name: "Codex" }) as HTMLInputElement).checked).toBe(true);
  });

  it("submits add_mcp_server with exactly the NewServer built from the fields", async () => {
    const { onAdded } = renderForm();
    type("Name", "files");
    type("Command", "npx");
    type("Arguments", "-y\n@acme/files@1.2.3");
    fireEvent.click(screen.getByRole("button", { name: "Add variable" }));
    type("Name the server sees", "ACME_TOKEN");
    type("Shell variable it reads", "MY_ACME_TOKEN");
    fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
    fireEvent.click(screen.getByRole("button", { name: "Add" }));

    const expected: NewServer = {
      name: "files",
      launch: { kind: "command", command: "npx", args: ["-y", "@acme/files@1.2.3"] },
      env: [{ key: "ACME_TOKEN", var: "MY_ACME_TOKEN" }],
      headers: [],
    };
    await waitFor(() => expect(onAdded).toHaveBeenCalled());
    expect(invokeMock).toHaveBeenCalledWith("add_mcp_server", { engineId: "codex", server: expected });
    expect(onAdded.mock.calls[0][1]).toEqual(ENGINES[1]);
    expect(onAdded.mock.calls[0][2]).toEqual(expected);
  });

  it("builds a URL server with header rows, and Bearer only on Authorization", async () => {
    renderForm();
    type("Name", "docs");
    fireEvent.click(screen.getByRole("button", { name: "URL" }));
    type("URL", "https://mcp.example.com/mcp");
    expect(screen.queryByLabelText("Command")).toBeNull();
    expect(screen.queryByRole("button", { name: "Add variable" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Add header" }));
    type("Header", "X-Org");
    expect(screen.queryByRole("switch", { name: "Send as a Bearer token" })).toBeNull();
    type("Header", "Authorization");
    fireEvent.click(screen.getByRole("switch", { name: "Send as a Bearer token" }));
    type("Shell variable it reads", "DOCS_TOKEN");
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("add_mcp_server", expect.anything()));
    expect(invokeMock).toHaveBeenCalledWith("add_mcp_server", {
      engineId: "claude-code",
      server: {
        name: "docs",
        launch: { kind: "url", url: "https://mcp.example.com/mcp", transport: "streamable-http" },
        env: [],
        headers: [{ name: "Authorization", var: "DOCS_TOKEN", scheme: "bearer" }],
      },
    });
  });

  it("has no input labelled for a variable's value", () => {
    renderForm();
    fireEvent.click(screen.getByRole("button", { name: "Add variable" }));
    const names = screen
      .getAllByRole("textbox")
      .map((el) => el.getAttribute("aria-label") ?? el.closest("label")?.textContent ?? "");
    expect(names.length).toBeGreaterThan(0);
    for (const n of names) expect(n).not.toMatch(/value|secret|token|password/i);
    expect(screen.queryByLabelText(/value/i)).toBeNull();
    // the only inputs are the named ones
    expect(screen.getByLabelText("Name the server sees")).toBeTruthy();
    expect(screen.getByLabelText("Shell variable it reads")).toBeTruthy();
  });

  it("shows the Codex line only when Codex is the chosen engine, the other two always", () => {
    renderForm();
    const codexLine = "Codex passes a variable under its own name only, so both names must match.";
    expect(screen.queryByText(codexLine)).toBeNull();
    expect(screen.getByText("An engine opened from Finder doesn't see variables set in a shell profile.")).toBeTruthy();
    expect(
      screen.getByText("Hanger never asks for the secret itself. Enter the name of a shell variable that Claude Code reads."),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
    expect(screen.getByText(codexLine)).toBeTruthy();
  });

  it("shows a refused engine's reason in secondary ink and disables its choice", () => {
    renderForm();
    const radio = screen.getByRole("radio", { name: "Gemini CLI" }) as HTMLInputElement;
    expect(radio.disabled).toBe(true);
    const line = screen.getByText(
      "Hanger can't add or remove Gemini CLI servers yet. It hasn't confirmed how Gemini CLI stores them.",
    );
    expect(line.className).toContain("text-ink-3");
    expect(line.className).not.toContain("danger");
  });

  it("leaves Add off until an engine, a name and a launch are there", () => {
    renderForm();
    const add = screen.getByRole("button", { name: "Add" }) as HTMLButtonElement;
    expect(add.disabled).toBe(true);
    type("Name", "x");
    expect(add.disabled).toBe(true);
    type("Command", "uvx");
    expect(add.disabled).toBe(false);
  });

  it("renders a check_mcp_server_entry warning before anything is submitted", async () => {
    findings = [{ check: "unpinned_package", key: "npx", pattern: "unpinned-version" }];
    renderForm();
    type("Name", "files");
    type("Command", "npx");
    type("Arguments", "-y\n@acme/files");
    expect(
      await screen.findByText("npx isn't pinned to a version here, so each start can fetch a different release."),
    ).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("check_mcp_server_entry", {
      server: expect.objectContaining({ name: "files" }),
    });
    expect(invokeMock).not.toHaveBeenCalledWith("add_mcp_server", expect.anything());
  });

  it("renders a secret finding with its fix and never a value", async () => {
    findings = [{ check: "plaintext_secret", key: "--token", pattern: "github-personal-access-token" }];
    renderForm();
    type("Name", "gh");
    type("Command", "gh-mcp");
    expect(await screen.findByText("--token holds what looks like a GitHub personal access token in plain text.")).toBeTruthy();
    expect(screen.getByText("Move it into a shell variable and refer to the variable.")).toBeTruthy();
  });

  it("says why an add failed through switchCopy and keeps the form", async () => {
    addResult = "already_there";
    renderForm();
    type("Name", "files");
    type("Command", "uvx");
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(await screen.findByText("files is already declared for Claude Code. Hanger changed nothing.")).toBeTruthy();
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("files");
  });

  it("fills from an initial NewServer (a Registry entry)", () => {
    renderForm({
      initial: {
        name: "acme",
        launch: { kind: "command", command: "npx", args: ["-y", "acme@1.0.0"] },
        env: [],
        headers: [],
      },
    });
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("acme");
    expect((screen.getByLabelText("Arguments") as HTMLTextAreaElement).value).toBe("-y\nacme@1.0.0");
  });

  it("calls onCancel", () => {
    const { onCancel } = renderForm();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
  });

  describe("Save in", () => {
    const REPO = {
      path: "/work/repo",
      engines: [
        { id: "claude-code", name: "Claude Code", engineKey: "claude_code", refused: "no_entry_write" },
        { id: "codex", name: "Codex", engineKey: "codex" },
        { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli", refused: "no_entry_write" },
      ] as AddEngine[],
    };
    const fill = () => {
      type("Name", "files");
      type("Command", "npx");
    };

    it("is absent without a repository", () => {
      renderForm();
      expect(screen.queryByText("Save in")).toBeNull();
    });

    it("offers both options with Your user settings chosen, and sends no project", async () => {
      renderForm({ repository: REPO });
      expect(screen.getByRole("radio", { name: "Your user settings" })).toHaveProperty("checked", true);
      expect(screen.getByRole("radio", { name: "This repository" })).toHaveProperty("checked", false);
      fill();
      fireEvent.click(screen.getByRole("button", { name: "Add" }));
      await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("add_mcp_server", expect.anything()));
      expect(invokeMock.mock.calls.find((c) => c[0] === "add_mcp_server")![1]).not.toHaveProperty("project");
    });

    it("This repository uses the repository's engines and sends its path as project", async () => {
      const { onAdded } = renderForm({ repository: REPO });
      fireEvent.click(screen.getByRole("radio", { name: "This repository" }));
      expect(screen.getByRole("radio", { name: "Claude Code" })).toHaveProperty("disabled", true);
      expect(screen.getByRole("radio", { name: "Gemini CLI" })).toHaveProperty("disabled", true);
      expect(screen.getByRole("radio", { name: "Codex" })).toHaveProperty("checked", true);
      fill();
      fireEvent.click(screen.getByRole("button", { name: "Add" }));
      await waitFor(() => expect(onAdded).toHaveBeenCalled());
      expect(invokeMock.mock.calls.find((c) => c[0] === "add_mcp_server")![1]).toMatchObject({
        engineId: "codex",
        project: "/work/repo",
      });
      expect(onAdded.mock.calls[0][3]).toBe("/work/repo");
    });

    it("reads the repository's engines live: a context update enables a refused choice", () => {
      const { rerender } = render(<AddServerForm engines={ENGINES} repository={REPO} onAdded={vi.fn()} onCancel={vi.fn()} />);
      fireEvent.click(screen.getByRole("radio", { name: "This repository" }));
      expect(screen.getByRole("radio", { name: "Gemini CLI" })).toHaveProperty("disabled", true);
      const updated = REPO.engines.map((e) => (e.id === "gemini-cli" ? { ...e, refused: undefined } : e));
      rerender(<AddServerForm engines={ENGINES} repository={{ ...REPO, engines: updated }} onAdded={vi.fn()} onCancel={vi.fn()} />);
      expect(screen.getByRole("radio", { name: "Gemini CLI" })).toHaveProperty("disabled", false);
    });

    it("a read_only refusal at repository scope says git tracks the file", async () => {
      addResult = "read_only";
      renderForm({ repository: REPO });
      fireEvent.click(screen.getByRole("radio", { name: "This repository" }));
      fill();
      fireEvent.click(screen.getByRole("button", { name: "Add" }));
      expect(await screen.findByText(readOnlyLine("repo_file_tracked", { engine: "Codex", server: "files" }))).toBeTruthy();
    });

    describe("when git tracks an engine's file in the repository", () => {
      const TRACKED = readOnlyLine("repo_file_tracked", { engine: "", server: "" });
      const tracked = (ids: string[]) => ({
        ...REPO,
        engines: [
          { id: "codex", name: "Codex", engineKey: "codex", ...(ids.includes("codex") && { refused: "repo_file_tracked" }) },
          { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli", ...(ids.includes("gemini-cli") && { refused: "repo_file_tracked" }) },
          { id: "claude-code", name: "Claude Code", engineKey: "claude_code", refused: "no_entry_write" },
        ] as AddEngine[],
      });

      it("disables that engine and says why with the signed line", () => {
        renderForm({ repository: tracked(["codex"]) });
        fireEvent.click(screen.getByRole("radio", { name: "This repository" }));
        expect(screen.getByRole("radio", { name: "Codex" })).toHaveProperty("disabled", true);
        expect(screen.getByRole("radio", { name: "Gemini CLI" })).toHaveProperty("checked", true);
        expect(screen.getByText(TRACKED)).toBeTruthy();
      });

      it("turns This repository off, with the same line, when every engine that could write there is tracked", () => {
        renderForm({ repository: tracked(["codex", "gemini-cli"]) });
        const radio = screen.getByRole("radio", { name: "This repository" });
        expect(radio).toHaveProperty("disabled", true);
        expect(radio.getAttribute("aria-description")).toBe(TRACKED);
      });

      it("keeps This repository on while one engine's file is free", () => {
        renderForm({ repository: tracked(["codex"]) });
        expect(screen.getByRole("radio", { name: "This repository" })).toHaveProperty("disabled", false);
      });

      it("does not turn it off for an engine Hanger cannot write at all", () => {
        renderForm({ repository: REPO });
        expect(screen.getByRole("radio", { name: "This repository" })).toHaveProperty("disabled", false);
      });
    });

    it("a needs_trust refusal at repository scope says the engine does not trust the folder", async () => {
      addResult = "needs_trust";
      renderForm({ repository: REPO });
      fireEvent.click(screen.getByRole("radio", { name: "This repository" }));
      fill();
      fireEvent.click(screen.getByRole("button", { name: "Add" }));
      expect(await screen.findByText(readOnlyLine("needs_trust", { engine: "Codex", server: "files" }))).toBeTruthy();
    });
  });

  describe("a refusal belongs to the engine it was about", () => {
    const refuse = async () => {
      addResult = "already_there";
      const view = renderForm();
      type("Name", "files");
      type("Command", "npx");
      fireEvent.click(screen.getByRole("button", { name: "Add" }));
      expect(await screen.findByRole("alert")).toBeTruthy();
      return view;
    };

    it("goes when another engine is picked", async () => {
      await refuse();
      fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("stays while the engine is unchanged", async () => {
      await refuse();
      fireEvent.change(screen.getByLabelText("Name"), { target: { value: "files2" } });
      fireEvent.click(screen.getByRole("radio", { name: "Claude Code" }));
      expect(screen.getByRole("alert")).toBeTruthy();
    });
  });
});
