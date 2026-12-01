// @vitest-environment happy-dom
import { describe, it, expect } from "vitest";
import fs from "fs";
import path from "path";

// The Agent's answer and a provider's error text are model- and network-supplied, and the Ask bar draws
// them as text nodes only. The old AgentPanel tests held that line; they went with the screen. This guard
// keeps it by refusing every DOM sink that parses a string as markup, in the files that draw an answer:
// the bar, its view, the reference chip, the install card and the band that holds it, and the message, conversation and
// tool primitives. The scan reads
// every line, comments included, so a note about a sink names it as "markup" rather than spelling it.

const SRC_ROOT = path.resolve(__dirname, "..");
const FILES = [
  "components/AskBar.tsx",
  "components/AskBarView.tsx",
  "components/AskSteps.tsx",
  "components/AskActions.tsx",
  "components/AgentReference.tsx",
  // The install card draws a stranger's file names and file text (plan 2026-12-01 5.5), in the band that holds it.
  "components/ProposalBand.tsx",
  "components/SkillInstallCard.tsx",
  // The inspector's Update line draws the install record's repository name, a stranger's, as a text node.
  "components/HangerSkillUpdate.tsx",
  "components/ui/message.tsx",
  "components/ui/conversation.tsx",
  "components/ui/tool.tsx",
];

const MARKUP_SINK = /dangerouslySetInnerHTML|innerHTML|insertAdjacentHTML|outerHTML/;

describe("No markup sinks where the Ask bar draws an answer", () => {
  it("reads every file it names, and none is empty", () => {
    // Guard against the detector silently scanning nothing, or a moved file dropping out of it.
    for (const rel of FILES) {
      const text = fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8");
      expect(text.length, rel).toBeGreaterThan(0);
    }
  });

  it("uses no dangerouslySetInnerHTML, innerHTML, insertAdjacentHTML or outerHTML", () => {
    const violations: string[] = [];
    for (const rel of FILES) {
      fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8")
        .split("\n")
        .forEach((line, i) => {
          if (MARKUP_SINK.test(line)) violations.push(`${rel}:${i + 1}: ${line.trim()}`);
        });
    }
    expect(violations, `Markup sinks found:\n${violations.join("\n")}`).toEqual([]);
  });
});
