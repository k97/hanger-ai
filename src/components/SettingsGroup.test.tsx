// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup, within } from "@testing-library/react";
import SettingsGroup from "./SettingsGroup";

afterEach(cleanup);

describe("SettingsGroup", () => {
  it("is a group named by its title", () => {
    render(
      <SettingsGroup title="Engines">
        <div>row</div>
      </SettingsGroup>,
    );
    const group = screen.getByRole("group", { name: "Engines" });
    expect(within(group).getByText("row")).toBeTruthy();
    // The title sits above the card, not inside it.
    expect(within(group).queryByText("Engines")).toBeNull();
  });

  it("draws no group role when it has no title", () => {
    render(
      <SettingsGroup>
        <div>row</div>
      </SettingsGroup>,
    );
    expect(screen.queryByRole("group")).toBeNull();
    expect(screen.getByText("row")).toBeTruthy();
  });

  it("separates its children with one rule between each, none around them", () => {
    render(
      <SettingsGroup title="Three">
        <div>a</div>
        {null}
        <div>b</div>
        {false}
        <div>c</div>
      </SettingsGroup>,
    );
    const group = screen.getByRole("group", { name: "Three" });
    expect(within(group).getAllByRole("separator")).toHaveLength(2);
  });

  it("draws a single child with no rule", () => {
    render(
      <SettingsGroup title="One">
        <div>a</div>
      </SettingsGroup>,
    );
    expect(screen.queryByRole("separator")).toBeNull();
  });

  it("renders the footer under the card, only when given", () => {
    const { rerender } = render(
      <SettingsGroup title="G">
        <div>row</div>
      </SettingsGroup>,
    );
    expect(screen.queryByText("Changes take effect at once.")).toBeNull();
    rerender(
      <SettingsGroup title="G" footer="Changes take effect at once.">
        <div>row</div>
      </SettingsGroup>,
    );
    const footer = screen.getByText("Changes take effect at once.");
    const card = screen.getByText("row").closest("[data-slot='settings-group-card']")!;
    expect(card.contains(footer)).toBe(false);
    expect(card.compareDocumentPosition(footer) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
