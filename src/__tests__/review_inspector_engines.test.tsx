// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import ReviewInspector from "../components/ReviewInspector";
import { deriveReviewIssues } from "../utils/reviewIssues";
import type { Inventory } from "../App";
import type { EngineStatusReply } from "../types/engineStatus";
import engineStatusReply from "./fixtures/engineStatusReply.json";

vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn(async () => {}) }));

const EMPTY: Inventory = {
  skills: [], agents: [], tools: [], rules: [], subagents: [], project_scans: [],
};

function issueFor(kind: "signed_out" | "settings_unreadable") {
  const r = structuredClone(engineStatusReply) as EngineStatusReply;
  const codex = r.engines.find((e) => e.engine_id === "codex")!;
  if (kind === "settings_unreadable") {
    codex.auth = { state: "signed_in", method: null };
    codex.settings[0].health = "unreadable";
  }
  return deriveReviewIssues(EMPTY, r.engines).issues[0];
}

function show(kind: "signed_out" | "settings_unreadable") {
  render(<ReviewInspector issue={issueFor(kind)} position={1} outOf={1} onSkip={vi.fn()} />);
}

describe("ReviewInspector — engine findings", () => {
  beforeEach(cleanup);

  it("a signed-out engine: G1's words, no path, no reversibility", () => {
    show("signed_out");
    expect(screen.getByText("Not signed in")).toBeTruthy();
    expect(screen.getByText("Codex's own status command says it isn't signed in.")).toBeTruthy();
    expect(screen.queryByText("Link lives at")).toBeNull();
    expect(screen.queryByText("Reversible")).toBeNull();
    expect(screen.queryByLabelText("Copy path")).toBeNull();
    expect(screen.queryByLabelText("Reveal in Finder")).toBeNull();
  });

  it("an unopenable settings file: its path is a settings file, not a link", () => {
    show("settings_unreadable");
    expect(screen.getByText("Can't open")).toBeTruthy();
    expect(screen.getByText("Something is at this path, but Hanger can't open it.")).toBeTruthy();
    expect(screen.getByText("Settings file")).toBeTruthy();
    expect(screen.queryByText("Link lives at")).toBeNull();
    expect(screen.queryByText("Reversible")).toBeNull();
    expect(screen.getByLabelText("Copy path")).toBeTruthy();
  });
});
