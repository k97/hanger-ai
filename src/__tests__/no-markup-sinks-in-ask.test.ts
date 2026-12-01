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
  // Model text is read as markdown here and in the renderer it uses (plan 2026-12-01, P4): both draw elements from data.
  "components/AskText.tsx",
  "components/MarkdownDoc.tsx",
  "components/AgentReference.tsx",
  // The install card draws a stranger's file names and file text (plan 2026-12-01 5.5), in the band that holds it.
  "components/ProposalBand.tsx",
  // Every other file that draws a document through MarkdownDoc: a stranger's skill file is model-grade untrusted text too.
  "components/AssetDetail.tsx",
  "components/McpServerDetail.tsx",
  "components/DesignSystemPane.tsx",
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

  // FILES is a hand list: a new file that draws an answer would pass unscanned until someone added it. This walks the
  // tree for the two ways a file comes to draw an answer's text, and fails on one that FILES does not name.
  it("names every Ask component and every file that imports MarkdownDoc", () => {
    const walk = (dir: string): string[] =>
      fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
        const full = path.join(dir, e.name);
        if (e.isDirectory()) return e.name === "__tests__" ? [] : walk(full);
        return /\.tsx?$/.test(e.name) && !/\.test\.tsx?$/.test(e.name) ? [full] : [];
      });
    const all = walk(SRC_ROOT).map((f) => path.relative(SRC_ROOT, f).split(path.sep).join("/"));
    const draws = all.filter(
      (rel) =>
        /^components\/Ask[^/]*\.tsx$/.test(rel) ||
        (rel !== "components/MarkdownDoc.tsx" && /["']\.{1,2}\/(?:[\w.-]+\/)*MarkdownDoc["']/.test(fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8"))),
    );
    expect(draws.length, "the walk found nothing to check").toBeGreaterThan(4);
    expect(draws.filter((rel) => !FILES.includes(rel)), "add these to FILES").toEqual([]);
  });
});
