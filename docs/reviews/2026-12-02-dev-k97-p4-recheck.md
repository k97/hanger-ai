# Gate --dev, re-check: the P4 fix commits (Ask markdown draws untrusted model text)

- Artifact: `git log 73d382b9..k97/p4` (13 commits plus the merge; 7 files outside `docs/reviews/`, +342 −45), read in full. Base `main` = 21fd5ab5.
- Pinned ref: `k97/p4` tip **c65023ac**. First review: `k97/p4-review:docs/reviews/2026-12-02-dev-k97-p4.md`, pinned 73d382b9.
- Reviewer: independent (a fresh session that did not write the code; no subagents; it fixed nothing).
- Scratch: detached worktrees `/tmp/p4-recheck` (gates), `/tmp/p4-recheck-mut` (mutations), `/tmp/p4-recheck-hostile` (harness), `/tmp/p4-recheck-main` (main, for the corpus); probes in `/tmp/p4-recheck-probe`. Nothing was written to the branch or the shared checkout.

**Verdict: Trim first**, for one finding (N1) that sits outside the fix commits but inside P4. Findings 1, 2, 4 and 7 of the first review are closed; 3 and 6 are changed (and 3 opened a regression, N2); 5, "Copy code" still owed Karthik's sign-off, is the one left open. No hostile input I tried produced anything but text: 0 disallowed elements, 0 attributes, 0 `openUrl` calls, 0 `window.open` calls. N1 is a different failure, the same class as first-review finding 1: text the reader never sees that "Copy answer" still copies. I found it by asking whether finding 1's invariant now holds in general. It does for HTML. It does not for three other shapes the parser reads and drops. If the coordinator rules N1 out of P4, the rest is **Ship**.

## First review's findings

| # | First review | Now | Evidence |
|---|---|---|---|
| 1 | `<!--` line vanished on screen, copied by Copy answer (blocking) | **Closed** for HTML comments; invariant **open** in other shapes (N1) | red `e63539bf` (5 failed), green `1650a6e7`: `toBlocks({answer})`, `opensComment = !o.answer && COMMENT_OPEN` (`skillDocument.ts`), `AskText` passes `answer: true`. 42 raw-HTML cases through the real `AskText` and the real `AskActions` copy: drawn text equals copied text in all but one, and that one is N1. Mutation M1 (comment path removed) red, 6 tests. |
| 2 | Unbounded nesting; no error boundary (blocking) | **Closed** | red `73ed902f`/`d9a523ad`, green `65ed01fd`/`9adc53fd`. Depth capped at 6 (`MAX_ANSWER_DEPTH`); `PlainOnError` boundary in `AskText.tsx`. Section (d), (e) below. M2, M3, M17 to M20 red. |
| 3 | T4.6 importer half could go blind; seven evasions | **Changed**: importer half fixed; the Ask half lost its floor, a regression (N2); three gaps unstated | `9ec2111f`. Section 3. |
| 4 | Open-fence claim false in comment, plan and test | **Closed** | red `f68960ae` (4 failed), green `bc672155`. An open fence now draws as its typed characters, no `pre`, no button. The `AskText.tsx` doc comment is now literally true. M13, M14 red. |
| 5 | "Copy code" unsigned | **Open**, unchanged | `src/utils/agentCopy.ts` has no diff in the range; the string appears in `DESIGN.md` and the first review only, not in `docs/plans/2026-12-02-decisions-round-64.md`. No new string was added by any fix commit. |
| 6 | Stream no-redraw pin weakened | **Changed**: option A applied; one of two weakened pins carries no note (N3) | `e5e9eb4b`, own commit, cause named. Section 4. |
| 7 | Quadratic inline regex (1 s at 16k `[` in JSC) | **Closed** | red `b41a1aed` (4 failed), green `d366ac7a`, `ANSWER_INLINE_CAP = 4000`. Bun/JSC parse-only: `"[".repeat(16000)` 63 ms (was 980); worst shape at the cap, four 4,000-character paragraphs of `[`, 250 ms; 5 MB of `[` 123 ms. M9 to M12 red. |

## Findings, ranked

### N1. The same hiding channel is still open: a closed fence's info string, a closing fence's trailing text and table cells past the header's width are drawn nowhere and copied by Copy answer
File: `src/utils/skillDocument.ts` (`FENCE` takes `(.*)` as the language and the drawing never shows it; the closing line is tested by prefix only, `CLOSING_FENCE = /^\s*```/`; `readTable` slices a row to the header's width), reached through `AskText.tsx`; the copy side is `AskActions.tsx:57`, which copies the raw string.
Lens: Verification.
Guideline: first-review finding 1 (plan section 6 "Raw HTML survives as text"; `answer.rs` header "Text is shown, never parsed"); `DESIGN.md` now says "anything the parser does not read left as the typed characters".
Why: verified through the real `AskText` (drawn) and `AskActions` (copied), marker word in each shape (`/tmp/p4-recheck-hostile/src/__hostile__/hidden.test.tsx`):
- `` ```HIDDENe\ncode\n``` ``: drawn `code`. A 50-word info string: drawn `code`. In a quote, `> ```HIDDEN…`: drawn `code`.
- `` ```\ncode\n``` HIDDENg `` and `` ```\ncode\n```HIDDENh ``: drawn `code`.
- `| a |\n|---|\n| b | HIDDENi |`: drawn `ab`.
The first two are one click from "Copy answer". An info string can hold the whole 16,000 characters. This is the first review's finding 1 with a different carrier; the first review's hostile section noted "the info string is not drawn at all" as correct, because Copy code copies only the fence's text, and did not weigh Copy answer. None of this is in the fix commits' diff, but it is P4's own doing: on `main` the answer was a plain `<p className="whitespace-pre-wrap">{b.text}</p>` (`AskBarView.tsx`, `git diff main k97/p4`), so nothing hid an info string from the reader. P4 created the channel by sending model text through the parser, and 73d382b9 had it too. The fixes' own test title ("what is drawn is what Copy answer copies") covers raw HTML only, and holds. Seventeen other shapes I tried (link and image titles, reference definitions, heading closers, task markers, hard-break markers, ordered-list start, an HTML tag, an entity, a rule with text) all draw their marker word.
Suggested action: in answer mode, read a fence only when its opening line has no info string beyond a short language word (or draw the info string), draw trailing text on a closing line, and draw cells past the header's width (or the whole row as text). Red tests that put a marker word in each of the five shapes and assert the drawn text contains it. Reword the `DESIGN.md` sentence until it is true.
Blocks push: **yes** by first-review finding 1's own standard.

### N2. The T4.6 guard's Ask half lost its floor in `9ec2111f` (a regression), and three gaps are not stated in its header
File: `src/__tests__/no-markup-sinks-in-ask.test.ts` (`asks`).
Lens: Verification (`verification.md`, "A live, green control can still assert nothing").
Why: planted in `/tmp/p4-recheck-mut`, run on the guard alone (3 tests): `asks` replaced by a pattern that matches nothing stays **green** at c65023ac, with or without an unlisted `components/AskZzz.tsx` planted. The same plant at 73d382b9 (`/tmp/p4-recheck-old`, the old pattern `/^components\/Ask[^/]*\.tsx$/` replaced by one that matches nothing) goes **red**, with or without the plant: `the walk found nothing to check: expected 4 to be greater than 4`. So the old combined `draws.length > 4` floor guarded the Ask half by accident of arithmetic (five Ask files), `9ec2111f` removed it, and the loose-scan comparison that replaced it covers only the importer half. The fix for first-review finding 3 opened this. Unstated gaps (all green): an `Ask*` directory with an `index.tsx` (`components/AskZzz/index.tsx`), an Ask file outside `components/` (`features/AskZzz.tsx`), and a non-Ask, non-MarkdownDoc file with a sink (`AnswerCard.tsx`, which was never in scope). The header states the barrel and run-time-path gaps; both reproduce.
Suggested action: assert `asks` contains `components/AskText.tsx` and `components/AskBarView.tsx` by name; add the directory and outside-`components/` shapes to the header's limits.
Blocks push: no.

### N3. One of two weakened stream pins carries no note, and `key={text}` will remount per streamed token in P3
File: `src/components/AskBarView.stream.test.tsx` ("shows the validated text in the same box when the model rephrased it in the call"), `src/components/AskText.tsx` (`<PlainOnError key={text}>`).
Lens: Verification.
Why: `e5e9eb4b` restores honesty for "keeps the same answer box…" (asserts box and text, and `expect(firstP()).not.toBe(firstBefore)` as a tripwire that goes red the day the preview goes through `AskText` with the same slot and text). The sibling test, renamed "…in the same box…", lost `expect(firstP()).toBe(before)` in `3b8b7718` and has no comment, so P3's note, which names one test, misses the other. Separately, when P3 sends streaming text through `AskText`, `key={text}` changes at every delta and remounts the whole parsed subtree and its fence-copy state per token.
Suggested action: put the same restore note on the second test; when P3 lands, key the boundary on something that changes only after a fault.
Blocks push: no.

### N4. A forced test edit shares a commit with its production change
File: `src/components/AskText.test.tsx` in `bc672155`.
Lens: Verification (`verification.md`, "Any edit to a test… forced by another change… committed separately").
Why: the open-fence assertion in "keeps an open bold, an open link and an open fence as visible text" was deleted in the fix commit, cause named in the body. Deleting it first would have left both commits green, so the exception for "no ordering leaves both commits passing" does not apply. Net coverage is stronger: `f68960ae` adds ten open-construct cases and the closed-fence cases. Process only.
Blocks push: no.

### Notes (no action asked)
- **Beyond the cap.** The 16,000-character cap (`TEXT_CAP`, `answer.rs`) is what makes every figure here bounded; nothing in `AskText` enforces it. 160,000 characters of fence pairs and 5 MB of one-character lines ran the vitest worker out of its 4 GB heap (happy-dom's DOM, not the parser: bun parses the 5 MB cases in under 310 ms). A 5 MB single line (`a`, `[`, `*`, `` ` ``, `- `, `>`, `|`, `#`) draws in 6 to 45 ms. The first reviewer's 10,000-cell case, three rows and 40k nodes, took 1.68 s under load 4 to 8 (3x the cap). At the cap, the worst shape (4,000 fence lines) takes 440 ms.
- **Fallback fault.** If `text` is not a string, the boundary's own fallback throws and the error goes to the next boundary up (verified); the type forbids it.
- **Lone `\r`.** `a\rb` draws `ab`; both cleaners strip it. Pre-existing.
- **Undrawn, unverified.** No screenshot exists for P4's UI claims; the app was not run (forbidden here). WKWebView behaviour on nesting is no longer a question (six levels), but data detectors and selection remain unverified as before.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| N1 | Fence info string, closing-fence trailer and over-wide table cells hidden on screen, copied by Copy answer | Verification | **Yes** |
| N2 | Guard's Ask half has no floor; three gaps unstated | Verification | No |
| N3 | Second stream pin unnoted; `key={text}` remounts per token in P3 | Verification | No |
| N4 | Forced test edit bundled with the fix | Verification | No |

## 1. Hostile answers through the real components

Harness `/tmp/p4-recheck-hostile/src/__hostile__/`: the first reviewer's 58 cases rerun unchanged (`first.test.tsx`: **58 of 58 pass**), plus 207 of mine (`mine.test.tsx` 143, `hidden` 23 (a 24th, `entity_hidden`, errored as a harness fault: its marker `HIDDEN&#x78;` did not match my own `/HIDDEN[a-z]/`, so it logged nothing and is not counted), `soft` 25, `cap` 11, `proto` 5), against `<AskText>` and `<AskActions>`, with `@tauri-apps/plugin-opener` mocked and `window.open` spied. Every case walks `baseElement` for tags outside the answer's set, any `href`, `src`, `srcset`, `style`, `on*`, `srcdoc`, `action`, any `a`, `img`, `iframe`, `script`, `style`, `link`, `object`, `embed`, `form`, `input`, clicks every element, and requires the only button to be **Copy code**.
- (a) **Held in every case**: 0 disallowed elements or attributes, 0 `openUrl`, 0 `window.open`.
- Raw HTML, 42 cases: `<!-- x -->` at line start, mid-line, trailing, multi-line, unterminated before a fence, indented, after NBSP or a zero-width character, inside a list item, quote, heading, table cell, after a table, in a code span, `<!-->`, `<!--->`, `<!---->`, a conditional comment; `<?php`, `<? echo`, `<![CDATA[`, `<!DOCTYPE>`, `<script>` as a block with blank lines and inline, `<style>` with `@import`, `<iframe>`, `<svg onload>`, an unclosed `<div class="x` and `<a href="…`, `a < b <c`, `&lt;script&gt;`, `&#60;!-- x --&#62;`, `<meta refresh>`, `<base>`, `<form>`, `<math xlink:href>`, `<%= %>`, `{{7*7}}`, `${jndi:…}`, `<details ontoggle>`, `<object>`, `<embed>`, `<link>`, bidi inside a comment.
- (b) **Drawn text equals copied text** for all of them except the one that carries a fence with an info string (N1). Structural cases (comment in a list, quote, heading, table, code span) compare after removing the markers the block consumes (`` ` > | # - `` and whitespace); `strictEqual` is recorded per case. The copied string is the raw input in every case (`writeText` called with `raw`).
- Links and images, 43 cases: entity-encoded `javascript:` (`&#106;`, `&#x6A;`, `&Tab;`, `&colon;`, `&NewLine;`), zero-width and control characters before the scheme, a Cyrillic `а`, `DATA:`, `data:text/html,<script>`, `VbScRiPt:`, `<…>` destinations, titles, collapsed, shortcut and full reference definitions, reference and inline images with `javascript:`, an image inside a link, an empty alt, autolinks of `javascript:`, `data:`, bare `www.`, `ftp:`, `tel:`, `sms:`, escaped brackets, a newline in link text, HTML in link text and URL, bidi and NUL in the URL, a footnote with `<img onerror>`, HTML in a table, heading, quote and list, a NUL in a fence info string, bidi after a closing fence, tag characters U+E0041 in text and fence, a braille blank. All text.
- Prototype-ish keys (`__proto__`, `constructor`, a reference definition named `__proto__`, a 20-digit list number): text, `Object.prototype` untouched.
- (c) **Never throws; under 1 s**, in vitest/V8 with happy-dom under load 4 to 25: 5,000- and 7,999-deep lists, ordered lists, 15,999 `>`, `> ` ×7,999, `- > ` mixes, 8,000 `>` lines, 16,000 `>` lines, 10,000 table cells (one row 577 ms, 100×100 331 ms), five-megabyte lines of `a`, `[`, `*`, `` ` ``, `- `, `>`, `|`, `#` (6 to 45 ms), runs of 16,000 `[`, `![`, `*`, `_`, `~`, `` ` ``, `<`, `|`, `\`, `&`, `[a](`, and 4,000 to 8,000 fence lines (at most 868 ms, at 3x the cap). The two cases that did not finish are in the notes. Parse-only timings in bun/JSC (the WKWebView engine) are listed under finding 7.
- (d) **Nesting**: twelve levels of `- `, `1. `, `> `, `>` and `- > ` each draw six structural levels and show every marker beyond (`- - - - - - TAIL` is the drawn text for `- ` ×12; `TAIL` always present); a twelve-line indentation-nested list draws six `li` and all twelve words; a fence at the sixth quote level keeps its `pre` and its Copy code button.
- (e) **Boundary**: with `toBlocks` forced to throw, and separately with `Blocks` forced to throw, `AskText` draws the plain text (`**kept** as typed`, the fence markers and the line break intact, bidi removed, no `strong`, `pre` or button) and an enclosing boundary never fires; a throwing sibling next to `AskText`, and a throwing parent, both reach the enclosing boundary (the answer's boundary swallows nothing outside itself); after a fault clears, the next text reads markdown again (`key`). M6 (key removed) and M7 (fallback uncleaned) go red.

## 2. The single-newline rule and the skill reader

25 shapes through `AskText` (`soft.test.tsx`): `a\nb` one `br`; a fence with newlines, no `br` inside it; text around a fence; inline code across a line break is not a code span (parsed per line, drawn as typed, pre-existing) and takes a `br`; the literal two-character backslash-n stays two characters in text, a code span and a fence (T58); `a\r\nb\r\nc` two `br`; a CRLF fence no `br`; trailing double space and backslash break one `br`, not two; lazy list and quote continuations one `br`; a table none; trailing newline none; blank-line runs one paragraph break. **Skill reader byte-identical**: the first reviewer's method, 1,500 files (`/tmp/p4-corpus.txt`, 36 of them with a line-start comment), `JSON.stringify(toBlocks(body))` plus the rendered `Blocks` HTML, at `main` 21fd5ab5 and at c65023ac: **0 differ, 0 missing**. `skillDocument.test.ts` 49 of 49, +41 lines, none removed.

## 3. The T4.6 guard

Planted in `/tmp/p4-recheck-mut`, each run on the guard file alone, removed after. **Red**: unlisted `Ask*.tsx`, `.ts`, `.jsx`, `.mjs`, and in `components/ask/`; an unlisted importer by `./MarkdownDoc`, `./MarkdownDoc.tsx`, `./markdowndoc`, a template-literal `import()`, a quoted `import()`, `require()`, `import * as`, `import type`, a multi-line import, an alias `@/components/MarkdownDoc`, `../components/MarkdownDoc` from `hooks/`; a re-export barrel in `utils/`. **Green (stated limits)**: `import("./Markdown" + "Doc")`; the importer of a barrel once the barrel is listed in `FILES`. **Green (unstated, N2)**: `components/AskZzz/index.tsx`, `features/AskZzz.tsx`, an `AnswerCard.tsx` with `dangerouslySetInnerHTML`. **Floor mutations**: `IMPORTER` replaced by a pattern that matches nothing: **red** (`the importer pattern no longer matches these files: AskText.tsx, …(3)`); `IMPORTER` and `LOOSE` both blind, nothing planted: green, red once an unlisted importer is planted (`naming` catches it); all three blind plus a plant: green, as it must be; `asks` blind: **green, N2**.

## 4. The stream pin and the preview

`git diff main...k97/p4 --stat -- src-tauri` is empty; no fix commit touches `wire/` or `runner.rs`. `fn streams` is defined once, the trait default `false` (`src-tauri/src/agent/wire/mod.rs:220`), with no override, so streaming stays dark for every provider. `AskBarView.tsx` is unchanged in the range; its preview path is the plain `<p className="whitespace-pre-wrap">` (`caret ? … : <AskText>`). The pin (option A) asserts the answer box is the same element, the text is the same words, and the first paragraph is a different element; the comment says why, says the guarantee is gone, and says what P3 restores. It is honest and the tripwire is real. See N3 for what it leaves out.

## 5. The caps and the open fence

Planted removals, all red (table below): paragraph cap off (M10, M9 at 4,001), heading and cell uncapped (M11, M12), open-fence branch off (M13), the closing search counting the opening line (M14). Tests pin the boundary at character 4,000 and 4,001, the budget shared across a paragraph's lines, the skill reader's lack of any cap, open `` ``` ``, `**`, `*`, `~~`, `` ` ``, `[half](`, `![alt](` as exactly their typed text with no element made, and a closed fence still a block with a Copy code button.

## 6. Existing tests and strings

Existing assertions changed in the range, each with its cause in the body: `9ec2111f` (the guard, own test commit; its `draws.length > 4` floor is replaced, see N2), `bc672155` (the open-fence assertion, in the fix commit, see N4), `e5e9eb4b` (the stream pin, own commit; the earlier `3b8b7718` edit is the first review's finding 6). `numstat` across the range: `skillDocument.test.ts` +41 −0; `AskText.test.tsx` +165 −4 (one helper moved to module scope, one open-fence assertion removed and re-asserted more strongly). None weakened. New strings: none. "Copy code" is still unsigned (finding 5).

## 7. Merge state

`git diff main k97/p4 --stat` is 15 files: P4's work, plus the first review's report. README: `bun run src/__tests__/readmeCounts.ts` printed "README counts already current" and left `git status` empty (the only README change against `main` is 321 to 322 test files, the new `AskText.test.tsx`). No Rust changed.

## 8. Gates on the tip (`/tmp/p4-recheck`, detached at c65023ac, each its own call)

Machine load is not quiet (70 users; idle 6 to 8; my own runs spike it). Every gate passed first time, so none was rerun.

| Gate | Result | `uptime` load (1 / 5 / 15 min) |
|---|---|---|
| `npx vitest run` | exit 0; 322 files, 3,590 tests passed, 23.7 s | before 6.66 / 7.49 / 8.10; after 31.98 / 13.02 / 10.05 |
| `bunx tsc --noEmit` | exit 0, no output | before 29.58 / 12.83 / 10.00; after 27.69 / 12.72 / 9.98 |
| `gitleaks detect --source .` | exit 0, 2,933 commits, no leaks | before 27.69 / 12.72 / 9.98; after 24.71 / 12.58 / 9.96 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, no leaks | before 24.71 / 12.58 / 9.96; after 24.73 / 12.79 / 10.05 |

`cargo test` was not run: no `src-tauri` diff, so nothing in it can move.

## Mutations (`/tmp/p4-recheck-mut`, detached; each reverted by writing back the exact text read; `git status` clean after)

Test set: `AskText`, `AskBarView`, `AskBarView.stream`, `AskActions`, `no-markup-sinks-in-ask`, `skillDocument` (232 tests). **22 planted, 0 stayed green** (M15 was withdrawn as a malformed plant before it ran, hence the gap in the numbering).

| # | Plant | Result |
|---|---|---|
| M1 | comment-as-text path removed (`opensComment` ignores `answer`) | red: 6, `AskText.test.tsx` |
| M2 | nesting cap dropped (`nests = true`) | red: 2 |
| M3 | error boundary removed | red: 14 (a throw takes the file's next renders with it) |
| M4 | link drawn through the non-plain branch (`plainLinks: false`), which is a `<button onClick={openUrl(href)}>` | red: 4, 2 files |
| M4b | a literal `<a href={span.href}>` wrapped round the link text in the plain branch (`MarkdownDoc.tsx`) | red: 4, `AskText.test.tsx` and `AskBarView.test.tsx` |
| M5 | `answer: true` dropped in `Parsed` | red: 12 |
| M6 | boundary `key={text}` removed | red: 1 |
| M7 | fallback not cleaned of invisible characters | red: 1 |
| M8 | depth cap 6 to 7 | red: 2 |
| M9 | inline cap 4000 to 4001 | red: 3, `skillDocument.test.ts` |
| M10 | inline budget not carried across lines | red: 1 |
| M11 | heading uncapped | red: 1 |
| M12 | table cell uncapped | red: 1 |
| M13 | open-fence branch removed | red: 4 |
| M14 | open-fence search includes the opening line | red: 4 |
| M16 | `softBreaks` off in `AskText` | red: 4 |
| M17 | quotes uncapped | red: 1 |
| M18 | lists uncapped | red: 2 |
| M19 | list-in-item depth not counted | red: 2 |
| M20 | quote depth not counted | red: 1 |
| M21 | `cleanAnswerText` dropped before parsing | red: 1 |
| M22 | fence copy carries the ``` markers | red: 1 |

The guard mutations (importer, loose, naming, asks) are in section 3; `asks` blind is the one that stayed green.

## Not done or not checked

The app was not run and no screenshot was taken (forbidden here); WKWebView behaviour is unverified (data detectors, selection). `#[ignore]` tests, `cargo test` and `gh` were not run. Beyond-cap inputs (160,000 characters of fences, 2.5 million lines) were not drawn in happy-dom; the backend cap is what bounds them, and I did not test that a stored or reopened answer passes through the same cap. One slip, reverted: my first `ln -s` for a scratch worktree landed inside the shared `node_modules` as `node_modules/node_modules` (the first reviewer's worktree already held a link); I removed it and confirmed it was gone.
