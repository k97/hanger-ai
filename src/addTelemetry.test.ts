import { beforeEach, describe, expect, it, vi } from "vitest";

// The one PostHog event an add sends (docs/telemetry.md, 2b). `capture` is replaced, so this shows what Hanger
// hands to PostHog and not what arrives.
const ph = vi.hoisted(() => ({ configured: true, capture: vi.fn() }));
vi.mock("./posthog", () => ({
  default: { capture: ph.capture },
  get isPostHogConfigured() {
    return ph.configured;
  },
}));

import { ADDED_KEYS, captureAdded } from "./addTelemetry";
import { ADD_LINES } from "./utils/switchCopy";

const WROTE_ONE = { engines_ticked: 1, engines_added: 1, engines_refused: 0, scope: "global", source: "form" } as const;

describe("captureAdded", () => {
  beforeEach(() => {
    ph.capture.mockReset();
    ph.configured = true;
  });

  it("sends mcp_server_added with exactly the pinned keys, and no first_refusal when nothing was refused", () => {
    captureAdded(WROTE_ONE);
    expect(ph.capture).toHaveBeenCalledTimes(1);
    expect(ph.capture.mock.calls[0][0]).toBe("mcp_server_added");
    // Spelled out here, so a key added to the module's own list cannot pass itself.
    expect(Object.keys(ph.capture.mock.calls[0][1]).sort()).toEqual(
      ["engines_added", "engines_refused", "engines_ticked", "scope", "source"]
    );
    expect(ph.capture.mock.calls[0][1]).toEqual(WROTE_ONE);
  });

  it("adds first_refusal, and only that, when an engine was refused", () => {
    captureAdded({ ...WROTE_ONE, engines_ticked: 2, engines_refused: 1, scope: "repository", first_refusal: "needs_trust" });
    expect(Object.keys(ph.capture.mock.calls[0][1]).sort()).toEqual(
      ["engines_added", "engines_refused", "engines_ticked", "first_refusal", "scope", "source"]
    );
    expect(ph.capture.mock.calls[0][1].first_refusal).toBe("needs_trust");
  });

  it("lists the same keys it sends", () => {
    expect([...ADDED_KEYS].sort()).toEqual(
      ["engines_added", "engines_refused", "engines_ticked", "first_refusal", "scope", "source"]
    );
  });

  it("drops a key the event does not list, even one that looks harmless", () => {
    captureAdded({
      ...WROTE_ONE,
      server_name: "SENTINEL-NAME",
      command: "SENTINEL-COMMAND",
      engine_id: "codex",
    } as unknown as Parameters<typeof captureAdded>[0]);
    const sent = ph.capture.mock.calls[0][1];
    expect(Object.keys(sent)).not.toContain("server_name");
    expect(JSON.stringify(sent)).not.toContain("SENTINEL");
    expect(Object.keys(sent)).toHaveLength(5);
  });

  it("sends a refusal code only when it is one the add table knows, and 'other' for anything else, never the text", () => {
    for (const text of ["Couldn't write /Users/someone/.codex/config.toml", "my_server", "a_server_name", "constructor", "toString", ""]) {
      ph.capture.mockReset();
      captureAdded({ ...WROTE_ONE, engines_refused: 1, first_refusal: text });
      expect(ph.capture.mock.calls[0][1].first_refusal, text).toBe("other");
    }
  });

  it("sends each of the add table's codes as it is", () => {
    const codes = Object.keys(ADD_LINES);
    expect(codes.length).toBeGreaterThan(20);
    for (const code of codes) {
      ph.capture.mockReset();
      captureAdded({ ...WROTE_ONE, engines_refused: 1, first_refusal: code });
      expect(ph.capture.mock.calls[0][1].first_refusal).toBe(code);
    }
  });

  it("sends 'unknown' for a scope or source outside its list, so a name cannot ride in either", () => {
    captureAdded({ ...WROTE_ONE, scope: "SENTINEL-NAME", source: "/Users/someone/repo" } as unknown as Parameters<typeof captureAdded>[0]);
    expect(ph.capture.mock.calls[0][1]).toMatchObject({ scope: "unknown", source: "unknown" });
    expect(JSON.stringify(ph.capture.mock.calls[0][1])).not.toMatch(/SENTINEL|someone/);
  });

  it("sends nothing when a figure is not a whole number from 0 to 99, rather than a figure that is false", () => {
    for (const bad of [-1, 1.5, 100, Number.NaN, "3" as unknown as number]) {
      captureAdded({ ...WROTE_ONE, engines_added: bad });
    }
    expect(ph.capture).not.toHaveBeenCalled();
  });

  it("sends nothing when PostHog is not configured", () => {
    ph.configured = false;
    captureAdded(WROTE_ONE);
    expect(ph.capture).not.toHaveBeenCalled();
  });
});
