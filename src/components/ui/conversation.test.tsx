// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Conversation, ConversationContent } from "./conversation";

afterEach(cleanup);

// happy-dom lays nothing out: scrollHeight, clientHeight and getBoundingClientRect are 0. Every figure below is
// stated by the test, so these pin the logic that reads them (which message is pinned, what the spacer and the
// pill do with the figures), not how it feels. The scroll feel is for the screenshot.
const geometry = (el: HTMLElement, scrollHeight: number, clientHeight: number) => {
  Object.defineProperty(el, "scrollHeight", { configurable: true, value: scrollHeight });
  Object.defineProperty(el, "clientHeight", { configurable: true, value: clientHeight });
};
const rect = (y: number) => ({ top: y, bottom: y, left: 0, right: 0, width: 0, height: 0, x: 0, y, toJSON: () => ({}) });
/** The list's top edge sits at 100 on screen, and `el` sits `y` down the list's content: its on-screen top moves
 *  as the list scrolls, as a real one does. */
const place = (log: HTMLElement, el: Element, y: number) => {
  log.getBoundingClientRect = () => rect(100);
  el.getBoundingClientRect = () => rect(100 + y - log.scrollTop);
};

const view = (anchorKey: string | undefined, lines = 1) => (
  <Conversation follow={false} anchorKey={anchorKey}>
    <ConversationContent>
      <p data-anchor-key="a">first question</p>
      <p data-anchor-key="b">second question</p>
      <p>{lines} lines of answer</p>
    </ConversationContent>
  </Conversation>
);

describe("Conversation, pinned to the new question", () => {
  it("scrolls the new question to the top of the list, with a gap", () => {
    const { rerender } = render(view(undefined));
    const log = screen.getByRole("log");
    geometry(log, 900, 300);
    place(log, log.querySelector('[data-anchor-key="b"]')!, 300);
    rerender(view("b"));
    expect(log.scrollTop).toBe(292);
  });

  it("moves again when the anchor changes, and not when it stays", () => {
    const { rerender } = render(view(undefined));
    const log = screen.getByRole("log");
    geometry(log, 900, 300);
    place(log, log.querySelector('[data-anchor-key="a"]')!, 60);
    place(log, log.querySelector('[data-anchor-key="b"]')!, 300);
    rerender(view("a"));
    expect(log.scrollTop).toBe(52);
    log.scrollTop = 120; // the reader moved
    rerender(view("a", 2));
    expect(log.scrollTop).toBe(120);
    rerender(view("b", 2));
    expect(log.scrollTop).toBe(292);
  });

  it("does not follow a longer answer once it is pinned", () => {
    const { rerender } = render(view(undefined));
    const log = screen.getByRole("log");
    geometry(log, 900, 300);
    place(log, log.querySelector('[data-anchor-key="b"]')!, 300);
    rerender(view("b"));
    const pinned = log.scrollTop;
    geometry(log, 3000, 300);
    rerender(view("b", 2));
    rerender(view("b", 3));
    expect(log.scrollTop).toBe(pinned);
  });

  it("leaves room under a short answer so the question can reach the top", () => {
    const { rerender } = render(view(undefined));
    const log = screen.getByRole("log");
    // 450 tall, the pin at 292: only 158 would sit under it, in a view 300 tall.
    geometry(log, 450, 300);
    place(log, log.querySelector('[data-anchor-key="b"]')!, 300);
    rerender(view("b"));
    const spacer = log.querySelector("[data-conversation-spacer]") as HTMLElement;
    expect(spacer.style.height).toBe("142px");
    // A long answer needs none.
    geometry(log, 1500, 300);
    rerender(view("b", 2));
    expect(spacer.style.height).toBe("0px");
  });
});

// D9: a status line appearing under the list shrinks it. The spacer was zeroed before it was measured, and the browser
// clamps scrollTop the moment layout reads scrollHeight, so the pinned question slid down to the foot and stayed there.
// happy-dom has no layout; this stands in a small one (the spacer adds to scrollHeight, and scrollTop is clamped to it
// when written and when scrollHeight is read) to pin the order of the reads. That the question really stays at the top
// of a live list is for a screenshot of the real app.
describe("Conversation, a list that shrinks under a pinned question", () => {
  it("keeps the question where it was pinned when the view gets shorter", () => {
    const { rerender } = render(view(undefined));
    const log = screen.getByRole("log");
    const spacer = log.querySelector("[data-conversation-spacer]") as HTMLElement;
    const px = (el: HTMLElement) => parseFloat(el.style.height) || 0;
    const CONTENT = 450;
    let client = 300;
    let top = 0;
    const clamp = () => Math.min(top, Math.max(0, CONTENT + px(spacer) - client));
    Object.defineProperty(spacer, "offsetHeight", { configurable: true, get: () => px(spacer) });
    Object.defineProperty(log, "clientHeight", { configurable: true, get: () => client });
    Object.defineProperty(log, "scrollHeight", {
      configurable: true,
      get: () => {
        top = clamp();
        return CONTENT + px(spacer);
      },
    });
    Object.defineProperty(log, "scrollTop", {
      configurable: true,
      get: () => top,
      set: (v: number) => {
        top = v;
        top = clamp();
      },
    });
    place(log, log.querySelector('[data-anchor-key="b"]')!, 300);
    rerender(view("b"));
    expect(log.scrollTop).toBe(292);
    client = 250; // a status block appears under the list
    rerender(view("b", 2));
    expect(log.scrollTop).toBe(292);
    expect(spacer.style.height).toBe("92px");
  });
});

describe("Conversation, the scroll-to-bottom pill", () => {
  const pill = () => screen.queryByRole("button", { name: "Scroll to bottom" });

  it("shows when more than 20px sit below the view, and hides when 20 or fewer do", () => {
    render(view(undefined));
    const log = screen.getByRole("log");
    geometry(log, 1000, 300);
    log.scrollTop = 0;
    fireEvent.scroll(log);
    expect(pill()).not.toBeNull();
    log.scrollTop = 680; // 20 below
    fireEvent.scroll(log);
    expect(pill()).toBeNull();
    log.scrollTop = 679; // 21 below
    fireEvent.scroll(log);
    expect(pill()).not.toBeNull();
  });

  it("takes the reader to the foot, and goes away", () => {
    render(view(undefined));
    const log = screen.getByRole("log");
    geometry(log, 1000, 300);
    fireEvent.scroll(log);
    fireEvent.click(pill()!);
    expect(log.scrollTop).toBe(1000);
    fireEvent.scroll(log);
    expect(pill()).toBeNull();
  });

  it("is not drawn when the host turns it off", () => {
    render(
      <Conversation follow={false} scrollButton={false}>
        <ConversationContent>lines</ConversationContent>
      </Conversation>,
    );
    const log = screen.getByRole("log");
    geometry(log, 1000, 300);
    log.scrollTop = 0;
    fireEvent.scroll(log);
    expect(pill()).toBeNull();
  });

  it("is not drawn in the following mode, the default", () => {
    render(
      <Conversation>
        <ConversationContent>lines</ConversationContent>
      </Conversation>,
    );
    const log = screen.getByRole("log");
    geometry(log, 1000, 300);
    log.scrollTop = 0;
    fireEvent.scroll(log);
    expect(pill()).toBeNull();
  });
});
