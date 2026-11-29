// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./prompt-input";
import { Tool, ToolHeader } from "./tool";
import { Conversation, ConversationContent, ConversationEmptyState } from "./conversation";
import { Message, MessageContent } from "./message";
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

describe("conversation (trimmed from Vercel AI Elements)", () => {
  // happy-dom lays nothing out, so the geometry the effect reads is stated.
  const geometry = (el: HTMLElement, scrollHeight: number, clientHeight: number) => {
    Object.defineProperty(el, "scrollHeight", { configurable: true, value: scrollHeight });
    Object.defineProperty(el, "clientHeight", { configurable: true, value: clientHeight });
  };

  it("is a log that holds its children", () => {
    render(
      <Conversation aria-label="Sample">
        <ConversationContent>
          <p>one line</p>
        </ConversationContent>
      </Conversation>,
    );
    expect(screen.getByRole("log", { name: "Sample" }).textContent).toBe("one line");
  });

  it("follows new content until the reader scrolls up, and again once they return", () => {
    const view = (n: number) => (
      <Conversation>
        <ConversationContent>{n} lines</ConversationContent>
      </Conversation>
    );
    const { rerender } = render(view(1));
    const log = screen.getByRole("log");
    geometry(log, 500, 100);
    rerender(view(2));
    expect(log.scrollTop).toBe(500);

    log.scrollTop = 0;
    fireEvent.scroll(log);
    geometry(log, 900, 100);
    rerender(view(3));
    expect(log.scrollTop).toBe(0);

    log.scrollTop = 800;
    fireEvent.scroll(log);
    geometry(log, 1200, 100);
    rerender(view(4));
    expect(log.scrollTop).toBe(1200);
  });

  it("still calls the host's onScroll", () => {
    const onScroll = vi.fn();
    render(<Conversation onScroll={onScroll} />);
    fireEvent.scroll(screen.getByRole("log"));
    expect(onScroll).toHaveBeenCalledTimes(1);
  });

  it("the empty state shows the host's words, and an icon only when given one", () => {
    const { rerender } = render(<ConversationEmptyState title="Sample title" description="Sample description" />);
    expect(screen.getByText("Sample title")).toBeTruthy();
    expect(screen.getByText("Sample description")).toBeTruthy();
    expect(screen.queryByTestId("mark")).toBeNull();
    rerender(<ConversationEmptyState title="Sample title" icon={<i data-testid="mark" />} />);
    expect(screen.getByTestId("mark")).toBeTruthy();
    expect(screen.queryByText("Sample description")).toBeNull();
  });
});

describe("message (trimmed from Vercel AI Elements)", () => {
  it("sets the person's message apart from the answer, and renders model text as text", () => {
    const hostile = '<img src=x onerror=boom> **bold**';
    const { container } = render(
      <>
        <Message from="user">
          <MessageContent>Sample question</MessageContent>
        </Message>
        <Message from="assistant">
          <MessageContent>{hostile}</MessageContent>
        </Message>
      </>,
    );
    const rows = container.querySelectorAll(":scope > div");
    expect(rows[0].className).toContain("is-user");
    expect(rows[0].className).toContain("ml-auto");
    expect(rows[1].className).toContain("is-assistant");
    expect(rows[1].className).not.toContain("ml-auto");
    expect(container.querySelector("img")).toBeNull();
    expect(rows[1].textContent).toBe(hostile);
  });

  it("does not pass `from` to the DOM", () => {
    const { container } = render(<Message from="user" />);
    expect(container.firstElementChild?.hasAttribute("from")).toBe(false);
  });
});
