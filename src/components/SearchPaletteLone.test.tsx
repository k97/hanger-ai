// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import SearchPalette, { type PaletteAction, type SearchHit } from "./SearchPalette";
import { invoke } from "@tauri-apps/api/core";
import { askAboutMachineAction } from "../utils/agentPalette";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const hit: SearchHit = { kind: "skill", id: "/s/ask-skill", path: "/s/ask-skill", name: "ask-skill", server: null, place: "global", snippet: "x", rank: 0 };

describe("⌘K — a lone result is the selected row", () => {
  beforeEach(() => vi.mocked(invoke).mockReset());
  afterEach(cleanup);

  const type = async (props: Partial<React.ComponentProps<typeof SearchPalette>>, hits: SearchHit[], q: string) => {
    vi.mocked(invoke).mockImplementation(async () => ({ hits, total: hits.length }));
    render(<SearchPalette open scannedAt={new Date(0)} onClose={() => {}} onPick={() => {}} {...props} />);
    const input = screen.getByLabelText("Search assets");
    fireEvent.change(input, { target: { value: q } });
    await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalled());
    await screen.findAllByRole("option");
    return input;
  };

  it("Enter runs 'Ask about my machine' when it is the only result, with no arrow first", async () => {
    const onMachine = vi.fn();
    const input = await type({ scanFreeActionsFor: (q) => askAboutMachineAction(q, onMachine) }, [], "ask about my");
    await waitFor(() => expect(document.querySelector("[cmdk-item][data-selected='true']")?.textContent).toContain("Ask about my machine"));
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onMachine).toHaveBeenCalledTimes(1);
  });

  it("selects nothing while the search has not answered, then the lone action once it has", async () => {
    vi.mocked(invoke).mockImplementation(() => new Promise((r) => setTimeout(() => r({ hits: [], total: 0 }), 500)));
    render(<SearchPalette open scannedAt={new Date(0)} onClose={() => {}} onPick={() => {}} scanFreeActionsFor={(q) => askAboutMachineAction(q, () => {})} />);
    fireEvent.change(screen.getByLabelText("Search assets"), { target: { value: "ask about my" } });
    await screen.findByText("Ask about my machine");
    expect(document.querySelector("[cmdk-item][data-selected='true']")).toBeNull();
    await new Promise((r) => setTimeout(r, 1000));
    expect(document.querySelector("[cmdk-item][data-selected='true']")?.textContent).toContain("Ask about my machine");
  });

  it("does not select an action when asset hits are also listed", async () => {
    await type({ scanFreeActionsFor: (q) => askAboutMachineAction(q, () => {}) }, [hit], "ask about my");
    expect(document.querySelector("[cmdk-item][data-selected='true']")?.textContent).toContain("ask-skill");
  });

  it("does not select a lone switch action: that writes a config", async () => {
    const onRun = vi.fn();
    const sw: PaletteAction = { id: "sw", label: "Turn demo off for Claude Code", onRun };
    const input = await type({ actionsFor: () => [sw] }, [], "demo");
    expect(document.querySelector("[cmdk-item][data-selected='true']")).toBeNull();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onRun).not.toHaveBeenCalled();
  });
});
