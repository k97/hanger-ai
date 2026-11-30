import { describe, expect, it } from "vitest";
import { providerText, threadTimeLabel } from "./agentLines";

const at = (y: number, m: number, d: number, h = 12) => new Date(y, m - 1, d, h).getTime();

describe("threadTimeLabel", () => {
  const now = at(2026, 11, 30, 9);
  it("says Today for any hour of today, even after now", () => {
    expect(threadTimeLabel(at(2026, 11, 30, 0), now)).toBe("Today");
    expect(threadTimeLabel(at(2026, 11, 30, 23), now)).toBe("Today");
  });
  it("says Yesterday across midnight, not 24 hours", () => {
    expect(threadTimeLabel(at(2026, 11, 29, 23), now)).toBe("Yesterday");
    expect(threadTimeLabel(at(2026, 11, 29, 1), at(2026, 11, 30, 0))).toBe("Yesterday");
  });
  it("gives the date after that, with the year only for another year", () => {
    expect(threadTimeLabel(at(2026, 11, 20), now)).toBe("Nov 20");
    expect(threadTimeLabel(at(2025, 12, 31), now)).toBe("Dec 31, 2025");
  });
});

describe("providerText", () => {
  it("prefers the message, trimmed", () => {
    expect(providerText({ http_status: 503, status: "UNAVAILABLE", message: "  overloaded  " })).toBe("overloaded");
  });
  it.each(["", "  ", "\n\t"])("falls to the status for a message of %j", (message) => {
    expect(providerText({ http_status: 503, status: "UNAVAILABLE", message })).toBe("UNAVAILABLE");
  });
  it("is null with neither, or with only blanks", () => {
    expect(providerText({ http_status: 503 })).toBeNull();
    expect(providerText({ http_status: 503, status: " ", message: " " })).toBeNull();
    expect(providerText(undefined)).toBeNull();
  });
});
