// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AskSteps } from "./AskSteps";
import { stepLine, toolTitle } from "../utils/agentCopy";

// The step line shows the words a search went out with (plan 2026-12-01 S1.4).
afterEach(cleanup);

describe("the step line", () => {
  it("is the tool's title and the words, as one line of text", () => {
    expect(toolTitle("search_skills")).toBe("Search for skills");
    expect(stepLine("search_skills", "terraform")).toBe("Search for skills · terraform");
    expect(stepLine("list_engines", null)).toBe("Engines on this Mac");
    expect(stepLine("list_engines", undefined)).toBe("Engines on this Mac");
  });

  it("is drawn for each call, with the details by position", () => {
    render(<AskSteps calls={["list_engines", "search_skills"]} details={[null, "pdf tools"]} live answered={false} />);
    const group = screen.getByTestId("ask-steps");
    expect(group.textContent).toContain("Engines on this Mac");
    expect(group.textContent).toContain("Search for skills · pdf tools");
    expect(group.textContent).not.toContain("Engines on this Mac ·");
  });

  it("draws markup in the words as text and nothing else", () => {
    const hostile = '<img src=x onerror="boom()"> <b>x</b>';
    render(<AskSteps calls={["search_skills"]} details={[hostile]} live answered={false} />);
    const group = screen.getByTestId("ask-steps");
    expect(group.textContent).toContain(hostile);
    expect(group.querySelector("img, b, script")).toBeNull();
  });

  it("reads as before when no details are given", () => {
    render(<AskSteps calls={["list_engines"]} live answered={false} />);
    expect(screen.getByTestId("ask-steps").textContent).toContain("Engines on this Mac");
  });
});
