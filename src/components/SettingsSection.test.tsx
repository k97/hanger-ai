// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import SettingsSection from "./SettingsSection";

afterEach(cleanup);

describe("SettingsSection", () => {
  it("heads its groups with a level-3 heading", () => {
    render(
      <SettingsSection title="General">
        <div>group</div>
      </SettingsSection>,
    );
    expect(screen.getByRole("heading", { level: 3, name: "General" })).toBeTruthy();
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
    expect(screen.getByText("group")).toBeTruthy();
  });

  it("draws the heading before its children", () => {
    render(
      <SettingsSection title="Privacy">
        <div>group</div>
      </SettingsSection>,
    );
    const h = screen.getByRole("heading", { name: "Privacy" });
    expect(h.compareDocumentPosition(screen.getByText("group")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
