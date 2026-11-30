// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import ProposalPill from "./ProposalPill";
import type { Preview } from "../types/mcpProposals";

afterEach(cleanup);

const P: Preview = {
  id: "00000000-0000-4000-8000-000000000001",
  at_ms: 1795566217263,
  expires_at_ms: 1795566817263,
  asked_by: "Engine A",
  undo: false,
  name: "alpha",
  to: "off",
  target: { kind: "server", engine_id: "x", engine_name: "Engine X", config_path: "~/.x/config.toml" },
  change: { type: "nothing" },
};

describe("ProposalPill", () => {
  it("renders nothing when count is 0", () => {
    const { container } = render(
      <ProposalPill pending={{ proposals: [], count: 0 }} onReview={() => {}} reviewLabel="Review" />
    );
    expect(container.innerHTML).toBe("");
  });

  it("renders nothing before the first answer", () => {
    const { container } = render(<ProposalPill pending={null} onReview={() => {}} reviewLabel="Review" />);
    expect(container.innerHTML).toBe("");
  });

  it("reads the one proposal's line, with Review", () => {
    const onReview = vi.fn();
    render(<ProposalPill pending={{ proposals: [P], count: 1 }} onReview={onReview} reviewLabel="Review" />);
    expect(screen.getByText("Engine A asks to switch alpha off for Engine X")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    expect(onReview).toHaveBeenCalledTimes(1);
  });

  it("shows the backend's count, not the list's length", () => {
    // Synthetic: the backend always sends `count == proposals.len()`. One
    // preview under a count of 4 proves the figure is the count.
    render(<ProposalPill pending={{ proposals: [P], count: 4 }} onReview={() => {}} reviewLabel="Review" />);
    expect(screen.getByText("4 changes are waiting for you")).toBeTruthy();
  });

  it("says a read in Hanger's Agent's words", () => {
    const read: Preview = { ...P, asked_by: null, to: null, name: "figma", target: { kind: "read", tool: "reach", engine_id: null } };
    render(<ProposalPill pending={{ proposals: [read], count: 1 }} onReview={() => {}} reviewLabel="Review" />);
    expect(screen.getByText("Hanger's Agent asks to read which engines reach figma")).toBeTruthy();
  });
});
