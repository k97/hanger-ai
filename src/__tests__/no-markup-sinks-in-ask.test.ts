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
  // whole tree for the two ways a file comes to draw an answer's text and fails on one FILES does not name:
  //   1. any script under components/ with an Ask* file or folder in its path, and any Ask*.tsx or .jsx anywhere in src;
  //   2. any file that so much as names MarkdownDoc (an import, a dynamic import, a re-export, in any case or path spelling).
  // The expected set comes from the tree, not from a number written here. For each half two scans are compared: the
  // pattern below, and a looser one (for MarkdownDoc, a line with import, export or require beside the name; for Ask, any
  // file under components/ or any .tsx whose path has a segment starting "ask" in any case). If a pattern finds fewer than
  // its loose scan does, it has stopped matching something and the test fails, so a regex that goes blind is red.
  // This is a tripwire on names. It cannot see a file that reaches MarkdownDoc through a barrel it does not name, or a
  // path built at run time: the barrel itself is caught (it names the file) and its importers are not. Also not seen: a
  // file that draws model text and is named neither Ask* nor MarkdownDoc (an AnswerCard.tsx), and an Ask*.ts outside
  // components/ (logic, not drawing: src/utils/askSubject.ts is one).
  it("names every Ask component and every file that names MarkdownDoc", () => {
    const walk = (dir: string): string[] =>
      fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
        const full = path.join(dir, e.name);
        if (e.isDirectory()) return e.name === "__tests__" ? [] : walk(full);
        return /\.[cm]?[jt]sx?$/.test(e.name) && !/\.test\.[cm]?[jt]sx?$/.test(e.name) ? [full] : [];
      });
    const all = walk(SRC_ROOT).map((f) => path.relative(SRC_ROOT, f).split(path.sep).join("/"));
    const text = new Map(all.map((rel) => [rel, fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8")]));
    const others = all.filter((rel) => rel !== "components/MarkdownDoc.tsx");

    const IMPORTER = /(?:\bfrom\s*|\bimport\s*\(?\s*|\brequire\s*\(\s*)["'`][^"'`]*\/MarkdownDoc(?:\.[a-z]+)?["'`]/i;
    const LOOSE = /\b(?:import|export|require)\b.*markdowndoc/i;
    const found = others.filter((rel) => IMPORTER.test(text.get(rel)!));
    const loose = others.filter((rel) => text.get(rel)!.split("\n").some((line) => LOOSE.test(line)));
    expect(all, "the walk found nothing to check").toContain("components/AskBarView.tsx");
    expect(
      loose.filter((rel) => !found.includes(rel)),
      "the importer pattern no longer matches these files",
    ).toEqual([]);

    const ASK = /^components\/(?:[^/]+\/)*Ask[^/]*(?:\/|\.[cm]?[jt]sx?$)|(?:^|\/)Ask[^/]*\.[cm]?[jt]sx$/;
    const asks = all.filter((rel) => ASK.test(rel));
    const looseAsks = all.filter((rel) => (rel.startsWith("components/") || /sx$/.test(rel)) && rel.split("/").some((seg) => /^ask/i.test(seg)));
    expect(
      looseAsks.filter((rel) => !asks.includes(rel)),
      "the Ask pattern no longer matches these files",
    ).toEqual([]);
    const naming = others.filter((rel) => /markdowndoc/i.test(text.get(rel)!));
    const missing = [...new Set([...asks, ...found, ...naming])].filter((rel) => !FILES.includes(rel));
    expect(missing, "add these to FILES").toEqual([]);
  });
});
