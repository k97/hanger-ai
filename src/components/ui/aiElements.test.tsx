// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./prompt-input";
import { Tool, ToolHeader } from "./tool";
import { Confirmation, ConfirmationAction, ConfirmationActions, ConfirmationRequest, ConfirmationTitle } from "./confirmation";

afterEach(cleanup);

const form = (onSubmit: () => void, disabled = false) =>
  render(
    <PromptInput onSubmit={onSubmit}>
      <PromptInputBody>
        <PromptInputTextarea aria-label="Q" value="" onChange={() => {}} />
      </PromptInputBody>
      <PromptInputFooter>
        <PromptInputSubmit disabled={disabled}>Ask</PromptInputSubmit>
      </PromptInputFooter>
    </PromptInput>,
  );

describe("prompt-input (trimmed from Vercel AI Elements)", () => {
  it("a form submit calls onSubmit", () => {
    const onSubmit = vi.fn();
    form(onSubmit);
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(onSubmit).toHaveBeenCalledTimes(1);
  });

  it("a disabled submit button does not", () => {
    const onSubmit = vi.fn();
    form(onSubmit, true);
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("Enter in the textarea is not a submit", () => {
    const onSubmit = vi.fn();
    form(onSubmit);
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter" });
    expect(onSubmit).not.toHaveBeenCalled();
  });
});

describe("tool (trimmed from Vercel AI Elements)", () => {
  it("ToolHeader shows its title and is not a button", () => {
    render(
      <Tool>
        <ToolHeader title="Reading the MCP servers" />
      </Tool>,
    );
    expect(screen.getByText("Reading the MCP servers")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("confirmation (trimmed from Vercel AI Elements)", () => {
  const card = (approval: { id: string } | undefined, onYes = vi.fn(), onNo = vi.fn()) =>
    render(
      <Confirmation approval={approval} state="approval-requested">
        <ConfirmationTitle>Asks to switch alpha off</ConfirmationTitle>
        <ConfirmationRequest>Hanger will run: x</ConfirmationRequest>
        <ConfirmationActions>
          <ConfirmationAction onClick={onYes}>Approve</ConfirmationAction>
          <ConfirmationAction onClick={onNo}>Decline</ConfirmationAction>
        </ConfirmationActions>
      </Confirmation>,
    );

  it("shows its request and both actions, and fires them", () => {
    const yes = vi.fn();
    const no = vi.fn();
    card({ id: "p1" }, yes, no);
    expect(screen.getByText("Asks to switch alpha off")).toBeTruthy();
    expect(screen.getByText("Hanger will run: x")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    fireEvent.click(screen.getByRole("button", { name: "Decline" }));
    expect(yes).toHaveBeenCalledTimes(1);
    expect(no).toHaveBeenCalledTimes(1);
  });

  it("is a plain group, not an alert", () => {
    card({ id: "p1" });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("draws nothing without an approval", () => {
    const { container } = card(undefined);
    expect(container.innerHTML).toBe("");
  });
});
