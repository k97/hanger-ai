// @vitest-environment happy-dom
/** ⌘K's "Ask about {name}" selects the asset and focuses the Ask bar's field, even when the inspector
 *  mounts in the same batch as the pick (it was closed, or a sheet screen was
 *  showing); it no longer lands on the inspector's Agent tab. A unit-level mock of the Tauri API: logic, not UI evidence. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act } from "@testing-library/react";
import App from "../App";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

const prefs: Record<string, string> = {};
const listeners: Record<string, Function> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, cb: any) => {
    listeners[event] = cb;
    return Promise.resolve(() => {});
  }),
}));

const SKILL = "/Users/demo/.claude/skills/pdf-forms";
let setupAsks = 0;
let annotated = true;
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) prefs[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return annotated ? [{ asset_path: SKILL, mechanism: "linked", reach: [], beyond: null }] : [];
    if (cmd === "get_engine_contexts") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") {
      setupAsks++;
      return { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", auto: false, busy: false };
    }
    if (cmd === "search_assets")
      return { hits: [{ kind: "skill", id: SKILL, path: SKILL, name: "pdf-forms", server: null, place: "global", snippet: "pdf-forms", rank: 0 }], total: 1 };
    return null;
  }),
}));

const open = async (start: string, inspector: string) => {
  Object.assign(prefs, {
    onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: "false",
    sidebar_width: "240", selected_sidebar_item: start, inspector_open: inspector,
  });
  render(<App />);
  await waitFor(() => expect(listeners["scan://complete"]).toBeDefined());
  await act(async () => {
    await listeners["scan://complete"]({
      payload: {
        inventory: {
          agents: [], tools: [], rules: [], subagents: [], project_scans: [],
          skills: [{ id: "1", name: "pdf-forms", description: "", version: "1", path: SKILL, scope: { Global: { agent: "claude-code" } } }],
        },
      },
    });
  });
  fireEvent.keyDown(window, { key: "k", metaKey: true });
  fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: "pdf" } });
  fireEvent.click(await screen.findByText("Ask about pdf-forms"));
};

const search = async () => {
  fireEvent.keyDown(window, { key: "k", metaKey: true });
  fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: "pdf" } });
  // The hit's name and its snippet both read "pdf-forms": the palette has drawn its answer.
  await screen.findAllByText("pdf-forms");
};

const agentSelected = () => screen.queryByRole("tab", { name: "Agent" })?.getAttribute("aria-selected") === "true";
const barFocused = () => document.activeElement === screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" });

describe("⌘K Ask about", () => {
  beforeEach(() => {
    cleanup();
    setupAsks = 0;
    annotated = true;
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(cleanup);

  it("focuses the bar with the inspector closed, and leaves the Agent tab alone", async () => {
    await open("profile", "false");
    await waitFor(() => expect(barFocused()).toBe(true));
    expect(agentSelected()).toBe(false);
  });

  it("focuses the bar from a sheet screen, and leaves the Agent tab alone", async () => {
    await open("plugins", "true");
    await waitFor(() => expect(barFocused()).toBe(true));
    expect(agentSelected()).toBe(false);
  });

  it("offers no Ask about for a hit the backend has no annotation for", async () => {
    annotated = false;
    Object.assign(prefs, {
      onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: "false",
      sidebar_width: "240", selected_sidebar_item: "profile", inspector_open: "true",
    });
    render(<App />);
    await waitFor(() => expect(listeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await listeners["scan://complete"]({
        payload: {
          inventory: {
            agents: [], tools: [], rules: [], subagents: [], project_scans: [],
            skills: [{ id: "1", name: "pdf-forms", description: "", version: "1", path: SKILL, scope: { Global: { agent: "claude-code" } } }],
          },
        },
      });
    });
    await search();
    expect(screen.queryByText("Ask about pdf-forms")).toBeNull();
  });
});
