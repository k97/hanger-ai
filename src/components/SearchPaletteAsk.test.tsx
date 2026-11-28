// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import SearchPalette, { type SearchHit } from "./SearchPalette";
import { invoke } from "@tauri-apps/api/core";
import { askAboutAction, askAboutMachineAction } from "../utils/agentPalette";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const hit = (kind: SearchHit["kind"], name: string, over: Partial<SearchHit> = {}): SearchHit => ({
  kind, id: `/s/${name}`, path: `/s/${name}`, name, server: null, place: "global", snippet: name, rank: 0, ...over,
});

describe("⌘K — Ask about", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });
  afterEach(cleanup);

  const open = async (hits: SearchHit[], onAsk = vi.fn(), onMachine = vi.fn()) => {
    vi.mocked(invoke).mockImplementation(async () => ({ hits, total: hits.length }));
    render(
      <SearchPalette
        open
        scannedAt={new Date(0)}
        onClose={() => {}}
        onPick={() => {}}
        hitActionFor={(h) => askAboutAction(h, onAsk)}
        scanFreeActionsFor={(q) => askAboutMachineAction(q, onMachine)}
      />,
    );
    fireEvent.change(screen.getByLabelText("Search assets"), { target: { value: "pdf" } });
    await waitFor(() => expect(screen.getAllByRole("option").length).toBeGreaterThan(0));
    return { onAsk, onMachine };
  };

  it("offers 'Ask about {name}' with its caption for the top hit, and runs it", async () => {
    const { onAsk } = await open([hit("skill", "pdf-forms"), hit("rule", "pdf-style")]);
    const row = await screen.findByText("Ask about pdf-forms");
    expect(row.closest("[cmdk-item]")?.textContent).toContain("Opens the Agent tab");
    expect(screen.queryByText("Ask about pdf-style")).toBeNull();
    fireEvent.click(row);
    expect(onAsk).toHaveBeenCalledWith(expect.objectContaining({ name: "pdf-forms" }));
  });

  it("names an MCP server by the server, not by a tool", async () => {
    await open([hit("mcp_tool", "pdf_fill", { server: "pdf-server", id: "/c.json:pdf-server" })]);
    expect(await screen.findByText("Ask about pdf-server")).toBeTruthy();
  });

  it("offers nothing for no hits", async () => {
    vi.mocked(invoke).mockImplementation(async () => ({ hits: [], total: 0 }));
    render(<SearchPalette open scannedAt={new Date(0)} onClose={() => {}} onPick={() => {}} hitActionFor={(h) => askAboutAction(h, () => {})} />);
    fireEvent.change(screen.getByLabelText("Search assets"), { target: { value: "zzz" } });
    await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalled());
    expect(screen.queryByText(/Ask about/)).toBeNull();
  });

  it("offers 'Ask about my machine' for a query that names it, before any scan", () => {
    const onMachine = vi.fn();
    render(
      <SearchPalette open scannedAt={null} onClose={() => {}} onPick={() => {}} scanFreeActionsFor={(q) => askAboutMachineAction(q, onMachine)} />,
    );
    fireEvent.change(screen.getByLabelText("Search assets"), { target: { value: "ask about my" } });
    fireEvent.click(screen.getByText("Ask about my machine"));
    expect(onMachine).toHaveBeenCalledTimes(1);
  });

  it("does not offer it for an unrelated query", () => {
    expect(askAboutMachineAction("presets", () => {})).toEqual([]);
  });
});
