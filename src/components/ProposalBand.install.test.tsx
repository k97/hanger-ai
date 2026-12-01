// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/react";
import ProposalBand from "./ProposalBand";
import { SAMPLE_INSTALL_PROPOSAL, SAMPLE_PROPOSALS, sampleReadInstallFile } from "../data/designSystemFixtures";
import type { Preview } from "../types/mcpProposals";

afterEach(cleanup);

const band = (proposals: Preview[], onDecide = vi.fn(), readFile = vi.fn(sampleReadInstallFile)) =>
  render(<ProposalBand proposals={proposals} onDecide={onDecide} isBusy={() => false} approveLabel="Approve" declineLabel="Decline" readFile={readFile} />);

describe("ProposalBand with an install", () => {
  it("heads the install with its ask line, says what Hanger will add, draws the card, and decides on the buttons", async () => {
    const onDecide = vi.fn();
    band([SAMPLE_INSTALL_PROPOSAL], onDecide);
    expect(screen.getByText("Hanger's Agent asks to install pdf-forms from sample-org/agent-skills")).toBeTruthy();
    expect(screen.getByText("Hanger will add pdf-forms from sample-org/agent-skills to the global store. These are all of its files:")).toBeTruthy();
    expect(screen.getByTestId("skill-install-card")).toBeTruthy();
    // SKILL.md opened at once, through the band's reader.
    await waitFor(() => expect(screen.getByText("# PDF forms")).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    expect(onDecide).toHaveBeenCalledWith(SAMPLE_INSTALL_PROPOSAL, true);
  });

  it("draws no card for another kind of proposal, and none for an install Hanger cannot read", () => {
    band([SAMPLE_PROPOSALS[0]]);
    expect(screen.queryByTestId("skill-install-card")).toBeNull();
    cleanup();
    const gone: Preview = { ...SAMPLE_INSTALL_PROPOSAL, change: { type: "unavailable", code: "staging_changed" } };
    band([gone]);
    expect(screen.queryByTestId("skill-install-card")).toBeNull();
    expect(screen.getByText("Hanger can't make this change now. The files for pdf-forms changed on this Mac after Hanger fetched them, so it wrote nothing.")).toBeTruthy();
  });
});
