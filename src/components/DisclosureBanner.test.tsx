// @vitest-environment happy-dom
import { render, screen, fireEvent, within } from "@testing-library/react";
import { describe, it, expect } from "vitest";
import DisclosureBanner from "./DisclosureBanner";

describe("DisclosureBanner", () => {
  it("renders collapsed by default with single-line summary row", () => {
    render(
      <DisclosureBanner variant="warning" summary="scan warning" count={1}>
        <div>Warning Detail Content</div>
      </DisclosureBanner>
    );

    const button = screen.getByRole("button", { name: /1 scan warning/i });
    expect(button).toBeDefined();
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("Warning Detail Content")).toBeNull();
  });

  it("pluralises summary correctly when count > 1", () => {
    render(
      <DisclosureBanner variant="warning" summary="scan warning" count={3}>
        <div>Warning Detail Content</div>
      </DisclosureBanner>
    );

    const button = screen.getByRole("button", { name: /3 scan warnings/i });
    expect(button).toBeDefined();
  });

  it("expands content region on click with max-height 240px and internal overflow scroll", () => {
    render(
      <DisclosureBanner variant="warning" summary="scan warning" count={2}>
        <div data-testid="children-content">Warning 1, Warning 2</div>
      </DisclosureBanner>
    );

    const button = screen.getByRole("button", { name: /2 scan warnings/i });
    fireEvent.click(button);

    expect(button.getAttribute("aria-expanded")).toBe("true");
    const content = screen.getByTestId("children-content");
    expect(content).toBeDefined();
    const scrollContainer = content.parentElement;
    expect(scrollContainer?.getAttribute("style")).toContain("max-height: 240px");
  });

  it("renders the summary verbatim when no count is given — a sentence, not a tally", () => {
    const { container } = render(
      <DisclosureBanner variant="info" summary="Per-asset project links have not been recorded yet">
        <div>Why and what to do</div>
      </DisclosureBanner>
    );

    const button = container.querySelector("button");
    // No count prefix, no pluralisation surgery on the sentence.
    expect(button?.textContent).toBe("Per-asset project links have not been recorded yet");
  });

  it("supports defaultOpen prop", () => {
    render(
      <DisclosureBanner variant="error" summary="error notice" count={1} defaultOpen={true}>
        <div>Error Detail Content</div>
      </DisclosureBanner>
    );

    const button = screen.getByRole("button", { name: /1 error notice/i });
    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Error Detail Content")).toBeDefined();
  });

  // happy-dom lays nothing out, so this is a class-contract guard standing in for a screenshot: a one-line summary
  // is cut with an ellipsis, and a summary the person has to read in full wraps instead.
  it("cuts a long summary to one line by default", () => {
    const { container } = render(<DisclosureBanner variant="warning" summary="a long sentence">x</DisclosureBanner>);
    expect(within(container).getByText("a long sentence").className).toMatch(/\btruncate\b/);
  });

  it("wraps a summary when asked, never cutting it", () => {
    const { container } = render(
      <DisclosureBanner variant="warning" summary="a long sentence" wrap>
        x
      </DisclosureBanner>,
    );
    const summary = within(container).getByText("a long sentence");
    expect(summary.className).not.toMatch(/truncate|text-ellipsis|whitespace-nowrap|overflow-hidden/);
    expect(summary.className).toMatch(/break-words/);
    // The icons stay at the first line instead of floating to the middle of a wrapped one.
    expect(within(container).getByRole("button").className).toMatch(/items-start/);
  });
});
