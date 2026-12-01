import { Component, useMemo, type ReactNode } from "react";
import { ActionButton, useCopy } from "./AskActions";
import { CheckIcon, Square2StackIcon } from "./icons";
import { Blocks, type BlocksOptions } from "./MarkdownDoc";
import * as copy from "../utils/agentCopy";
import { toBlocks } from "../utils/skillDocument";

/**
 * Control characters other than a newline, and the invisible format characters that reorder or hide text. The backend's
 * `clean_text` (`agent/answer.rs`) removes the same set from a validated answer; the webview removes it again so
 * nothing it does can bring one back, and a test reads the Rust list so the two cannot drift apart unseen.
 */
const INVISIBLE =
  /[\u0000-\u0009\u000B-\u001F\u007F-\u009F­؀-؅؜۝܏᠎​-‏‪-‮⁠-⁤⁦-⁯﻿￹-￻\u{E0001}\u{E0020}-\u{E007F}]/gu;

export const cleanAnswerText = (text: string) => text.replace(INVISIBLE, "");

/** The corner button on a fence: its text only goes to the clipboard, and the icon turns into a check once it did. */
function FenceCopy({ text }: { text: string }) {
  const { copied, copyText } = useCopy();
  return (
    <>
      <ActionButton label={copied ? copy.ASK_COPIED : copy.ASK_COPY_CODE} onClick={() => copyText(text)}>
        {/* Square2StackIcon draws 1.2 times the size it is given (its optical factor): this is the 14 a row icon takes. */}
        {copied ? <CheckIcon size={14} aria-hidden="true" /> : <Square2StackIcon size={14 / 1.2} aria-hidden="true" />}
      </ActionButton>
      {copied && <span role="status" className="sr-only">{copy.ASK_COPIED}</span>}
    </>
  );
}

const OPTIONS: BlocksOptions = { plainLinks: true, codeLabel: true, code: (text) => <FenceCopy text={text} /> };

function Parsed({ text }: { text: string }) {
  const blocks = useMemo(() => toBlocks(cleanAnswerText(text), { softBreaks: true, answer: true }), [text]);
  return <Blocks blocks={blocks} options={OPTIONS} />;
}

/**
 * Whatever goes wrong drawing one answer's text, the person still gets the text: the plain paragraph the Ask card drew
 * before markdown. React has no hook for this; it is the one class here. It logs nothing, and `key={text}` below gives
 * the next text a fresh try.
 */
class PlainOnError extends Component<{ text: string; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? <p className="whitespace-pre-wrap break-words">{cleanAnswerText(this.props.text)}</p> : this.props.children;
  }
}

/**
 * One text block of a validated answer, read as markdown and drawn as React elements. The parser covers a document
 * subset and leaves anything else as text, so an unfinished `**`, an open fence or half a link shows as the characters
 * typed; a single newline is a line break, as in a chat; nothing here makes a link, an image or a script. The block is
 * parsed once per text, not once per render.
 */
export function AskText({ text }: { text: string }) {
  return (
    <div className="break-words [&>:last-child]:mb-0">
      <PlainOnError key={text} text={text}>
        <Parsed text={text} />
      </PlainOnError>
    </div>
  );
}
