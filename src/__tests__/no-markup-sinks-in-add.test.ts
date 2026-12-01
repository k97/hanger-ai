// @vitest-environment happy-dom
import { describe, it, expect } from "vitest";
import fs from "fs";
import path from "path";

// A pasted command, URL or JSON block is text the person got from somewhere else. The Add server screen draws it
// back as text nodes only, so no pasted line can become markup, a link or a navigation. This guard refuses every DOM
// sink that parses a string as markup, and every anchor, in the files that draw or read the paste. The scan reads
// every line, comments included, so a note about a sink names it as "markup" rather than spelling it.

const SRC_ROOT = path.resolve(__dirname, "..");
const FILES = [
  "components/PasteBox.tsx",
  "components/ReadBackCard.tsx",
  "components/EngineTickRows.tsx",
  "components/AddServerScreen.tsx",
  "components/ResultRows.tsx",
  "hooks/useAddServer.ts",
  "hooks/useNewServerCheck.ts",
  "utils/pasteServer.ts",
  "utils/addScreenCopy.ts",
];

const MARKUP_SINK = /dangerouslySetInnerHTML|innerHTML|insertAdjacentHTML|outerHTML/;
// A pasted URL is shown as text: an anchor, a `href` or a call that opens it would make it a link.
const LINK_MAKER = /<a[\s>]|href=|openUrl|window\.open|location\.(href|assign)/;
// The draft is never kept: no browser storage and no preference write.
const KEEPS_DRAFT = /localStorage|sessionStorage|indexedDB|set_preference/;

function violations(pattern: RegExp): string[] {
  const out: string[] = [];
  for (const rel of FILES) {
    fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8")
      .split("\n")
      .forEach((line, i) => {
        if (pattern.test(line)) out.push(`${rel}:${i + 1}: ${line.trim()}`);
      });
  }
  return out;
}

describe("No markup sinks, links or storage where the Add server screen draws a paste", () => {
  it("reads every file it names, and none is empty", () => {
    for (const rel of FILES) expect(fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8").length, rel).toBeGreaterThan(0);
  });

  it("uses no dangerouslySetInnerHTML, innerHTML, insertAdjacentHTML or outerHTML", () => {
    expect(violations(MARKUP_SINK)).toEqual([]);
  });

  it("makes no link out of a pasted address", () => {
    expect(violations(LINK_MAKER)).toEqual([]);
  });

  it("keeps the draft nowhere", () => {
    expect(violations(KEEPS_DRAFT)).toEqual([]);
  });
});
