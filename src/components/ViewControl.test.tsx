// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import { describe, it, expect, vi, afterEach } from "vitest";
import ViewControl, { type ViewControlProps } from "./ViewControl";

afterEach(cleanup);

const rows = (over: Partial<NonNullable<ViewControlProps["rows"]>> = {}) => ({
  grouping: "server" as const,
  sort: "attention" as const,
  onGroupingChange: vi.fn(),
  onSortChange: vi.fn(),
  ...over,
});
const show = (over: Partial<ViewControlProps["show"]> = {}) => ({
  unusedOnly: false,
  disabledReason: null,
  onChange: vi.fn(),
  ...over,
});

describe("ViewControl", () => {
  it("switches the list between one row per server and one per registration", async () => {
    const onGroupingChange = vi.fn();
    render(<ViewControl rows={rows({ onGroupingChange })} show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    fireEvent.click(screen.getByText("One per registration"));
    expect(onGroupingChange).toHaveBeenCalledWith("registration");
  });

  it("is a popover, not a blocking dialog", () => {
    // window.confirm/alert/prompt are banned across src/ by
    // no-blocking-dialogs.test.ts; this pins the intent at the call site too.
    render(<ViewControl rows={rows()} show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    expect(screen.getByRole("button", { name: "View" }).getAttribute("aria-expanded")).toBe("true");
  });

  it("opens on the Rows and Sort section labels, with the signed-off copy", () => {
    render(<ViewControl rows={rows()} show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    expect(screen.getByText("Rows")).toBeTruthy();
    expect(screen.getByText("One per server")).toBeTruthy();
    expect(screen.getByText("One per registration")).toBeTruthy();
    expect(screen.getByText("Sort")).toBeTruthy();
    expect(screen.getByText("Needs attention first")).toBeTruthy();
    expect(screen.getByText("Name")).toBeTruthy();
  });

  it("does not offer 'Tools, most first' — no field carries a per-server tool count yet", () => {
    render(<ViewControl rows={rows()} show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    expect(screen.queryByText("Tools, most first")).toBeNull();
  });

  it("calls onSortChange and closes the popover when a sort option is picked", () => {
    const onSortChange = vi.fn();
    render(<ViewControl rows={rows({ onSortChange })} show={show()} />);
    const trigger = screen.getByRole("button", { name: "View" });
    fireEvent.click(trigger);
    fireEvent.click(screen.getByText("Name"));
    expect(onSortChange).toHaveBeenCalledWith("name");
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
  });

  it("closes on Escape without calling either callback", () => {
    const onGroupingChange = vi.fn();
    const onSortChange = vi.fn();
    render(<ViewControl rows={rows({ onGroupingChange, onSortChange })} show={show()} />);
    const trigger = screen.getByRole("button", { name: "View" });
    fireEvent.click(trigger);
    expect(trigger.getAttribute("aria-expanded")).toBe("true");
    // At the document, where a keypress lands: the menu is Base UI's since
    // Task 3 of docs/plans/2026-11-26-global-list.md, and it listens there.
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(trigger.getAttribute("aria-expanded")).toBe("false");
    expect(onGroupingChange).not.toHaveBeenCalled();
    expect(onSortChange).not.toHaveBeenCalled();
  });

  it("marks the current grouping and sort as checked", () => {
    render(<ViewControl rows={rows({ grouping: "registration", sort: "name" })} show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    // Base UI's radio items are menu items, not <button>s (Task 3).
    const item = (text: string) => screen.getByText(text).closest("[role='menuitemradio']");
    expect(item("One per registration")?.getAttribute("aria-checked")).toBe("true");
    expect(item("One per server")?.getAttribute("aria-checked")).toBe("false");
    expect(item("Name")?.getAttribute("aria-checked")).toBe("true");
    expect(item("Needs attention first")?.getAttribute("aria-checked")).toBe("false");
  });

  it("offers Show on its own when no MCP rows are on screen", () => {
    render(<ViewControl show={show()} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    expect(screen.getByText("Show")).toBeTruthy();
    expect(screen.queryByText("Rows")).toBeNull();
    expect(screen.queryByText("Sort")).toBeNull();
    expect(screen.getAllByRole("menuitemradio").map((item) => item.textContent)).toEqual(["Everything", "Unused in 30 days"]);
  });

  it("turns the unused filter on and off from Show", () => {
    const onChange = vi.fn();
    const { unmount } = render(<ViewControl show={show({ onChange })} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    fireEvent.click(screen.getByText("Unused in 30 days"));
    expect(onChange).toHaveBeenLastCalledWith(true);
    unmount();
    render(<ViewControl show={show({ unusedOnly: true, onChange })} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    fireEvent.click(screen.getByText("Everything"));
    expect(onChange).toHaveBeenLastCalledWith(false);
  });

  it("draws a disabled choice's reason under it, and does not pick it", () => {
    const onChange = vi.fn();
    render(<ViewControl show={show({ disabledReason: "Needs 30 days of calls.", onChange })} />);
    fireEvent.click(screen.getByRole("button", { name: "View" }));
    const choice = screen.getByText("Unused in 30 days").closest("[role='menuitemradio']") as HTMLElement;
    expect(choice.getAttribute("aria-disabled")).toBe("true");
    expect(choice.textContent).toBe("Unused in 30 daysNeeds 30 days of calls.");
    fireEvent.click(choice);
    expect(onChange).not.toHaveBeenCalled();
  });
});
