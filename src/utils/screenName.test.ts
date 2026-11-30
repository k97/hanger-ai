import { describe, it, expect } from "vitest";
import { screenNameFor } from "./screenName";

/**
 * The sidebar's selected item is a screen id, or a repository path. GA4 gets
 * one of ten fixed names for it — never the path, which is the promise
 * docs/telemetry.md makes about what leaves the machine.
 */
describe("screenNameFor", () => {
  it("maps each rail screen to its reporting name", () => {
    expect(screenNameFor("profile")).toBe("my_machine");
    expect(screenNameFor("global")).toBe("my_machine");
    expect(screenNameFor("review")).toBe("needs_review");
    expect(screenNameFor("linkmap")).toBe("link_map");
    expect(screenNameFor("recent")).toBe("recent");
    expect(screenNameFor("presets")).toBe("presets");
    expect(screenNameFor("plugins")).toBe("plugins");
    expect(screenNameFor("settings")).toBe("settings");
    // Discovery is gone; a stored id of it is not a screen and never leaves as itself.
    expect(screenNameFor("discovery")).toBe("repo");
    // The Agent screen went with the Ask bar (2026-11-30): its id is no screen either.
    expect(screenNameFor("agent")).toBe("repo");
    expect(screenNameFor("design")).toBe("design_system");
  });

  it("reports Global on any tab as my_machine: a tab is not a screen", () => {
    expect(screenNameFor("global:Engines")).toBe("my_machine");
    expect(screenNameFor("global:Tools")).toBe("my_machine");
  });

  it("reports any repository path as 'repo', never the path", () => {
    expect(screenNameFor("/Users/someone/Work/Labs/hanger-ai")).toBe("repo");
    expect(screenNameFor("C:\\Users\\someone\\repo")).toBe("repo");
  });

  it("never lets an unknown id through as itself", () => {
    expect(screenNameFor("not-a-screen")).toBe("repo");
    expect(screenNameFor("")).toBe("repo");
  });
});
