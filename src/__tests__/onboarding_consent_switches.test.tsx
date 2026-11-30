// @vitest-environment happy-dom
/**
 * The onboarding consent rows are switches, not bare checkboxes.
 *
 * Karthik's page feedback: the two native checkboxes were barely visible and
 * unlabelled to assistive tech. Each row is now a Switch named by its row
 * text; defaults and what Continue saves are unchanged
 * (`consent_default.test.tsx` pins the defaults from the same angle).
 * happy-dom lays nothing out, so how the switches look is not asserted here.
 */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

import { invoke } from "@tauri-apps/api/core";

function mountWith(consentUsage: string | null) {
  (invoke as any).mockImplementation((cmd: string, args?: any) => {
    if (cmd === "get_preference") {
      if (args?.key === "onboarding_complete") return Promise.resolve("false");
      if (args?.key === "consent_usage") return Promise.resolve(consentUsage);
      return Promise.resolve(null);
    }
    if (cmd === "get_linked_directories") return Promise.resolve([]);
    return Promise.resolve();
  });
  return render(<App />);
}

async function openConsent() {
  await waitFor(() => expect(screen.getByText("Welcome to Hanger")).toBeDefined());
  fireEvent.click(screen.getByText("Get started"));
  return {
    crash: screen.getByRole("switch", { name: /Enable crash reporting/ }),
    usage: screen.getByRole("switch", { name: /Enable usage analytics/ }),
  };
}

describe("onboarding consent switches", () => {
  beforeEach(() => vi.clearAllMocks());
  afterEach(() => cleanup());

  it("has no checkbox left on the consent card", async () => {
    mountWith(null);
    await openConsent();
    expect(screen.queryAllByRole("checkbox")).toHaveLength(0);
  });

  it("keeps the defaults: crash off, usage on when never set", async () => {
    mountWith(null);
    const { crash, usage } = await openConsent();
    expect(crash.getAttribute("aria-checked")).toBe("false");
    expect(usage.getAttribute("aria-checked")).toBe("true");
  });

  it("keeps a stored refusal of usage analytics", async () => {
    mountWith("false");
    const { usage } = await openConsent();
    expect(usage.getAttribute("aria-checked")).toBe("false");
  });

  it("a click toggles a switch", async () => {
    mountWith(null);
    const { crash } = await openConsent();
    fireEvent.click(crash);
    expect(crash.getAttribute("aria-checked")).toBe("true");
  });

  it("Space toggles a switch from the keyboard", async () => {
    mountWith(null);
    const { usage } = await openConsent();
    usage.focus();
    fireEvent.keyDown(usage, { key: " " });
    fireEvent.keyUp(usage, { key: " " });
    expect(usage.getAttribute("aria-checked")).toBe("false");
  });

  it("a click on the row's text toggles it", async () => {
    mountWith(null);
    const { crash } = await openConsent();
    fireEvent.click(screen.getByText("Send anonymised error traces."));
    expect(crash.getAttribute("aria-checked")).toBe("true");
  });

  it("Continue saves what the switches show", async () => {
    mountWith(null);
    const { crash, usage } = await openConsent();
    fireEvent.click(crash);
    fireEvent.click(usage);
    fireEvent.click(screen.getByText("Continue"));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_preference", { key: "consent_crash", value: "true" }),
    );
    expect(invoke).toHaveBeenCalledWith("set_preference", { key: "consent_usage", value: "false" });
  });
});
