// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import SettingsRow from "./SettingsRow";

afterEach(cleanup);

describe("SettingsRow", () => {
  it("pairs its label with a native control through htmlFor", () => {
    render(
      <SettingsRow label="Crash reports" htmlFor="crash">
        <input id="crash" type="checkbox" />
      </SettingsRow>,
    );
    const box = screen.getByLabelText("Crash reports");
    expect(box.id).toBe("crash");
    expect(screen.getByText("Crash reports").tagName).toBe("LABEL");
  });

  it("draws a plain label, not a <label>, when there is no htmlFor", () => {
    render(
      <SettingsRow label="Theme">
        <div role="group" aria-label="Theme" />
      </SettingsRow>,
    );
    expect(screen.getByText("Theme").tagName).not.toBe("LABEL");
  });

  it("renders the description only when one is given", () => {
    const { rerender, container } = render(
      <SettingsRow label="Editor">
        <button>Choose</button>
      </SettingsRow>,
    );
    expect(container.querySelector("[data-slot='settings-row-description']")).toBeNull();
    rerender(
      <SettingsRow label="Editor" description="The app that opens your files.">
        <button>Choose</button>
      </SettingsRow>,
    );
    expect(screen.getByText("The app that opens your files.")).toBeTruthy();
  });

  it("puts the control in its own slot and `below` after the row, full width", () => {
    render(
      <SettingsRow label="Import" below={<p>Are you sure?</p>}>
        <button>Import…</button>
      </SettingsRow>,
    );
    const control = screen.getByRole("button", { name: "Import…" });
    const below = screen.getByText("Are you sure?");
    expect(control.closest("[data-slot='settings-row-control']")).toBeTruthy();
    expect(below.closest("[data-slot='settings-row-control']")).toBeNull();
    expect(control.compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("draws no below slot when none is given", () => {
    const { container } = render(
      <SettingsRow label="Theme">
        <button>x</button>
      </SettingsRow>,
    );
    expect(container.querySelector("[data-slot='settings-row-below']")).toBeNull();
  });
});
