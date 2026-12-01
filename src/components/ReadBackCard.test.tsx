// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import ReadBackCard from "./ReadBackCard";
import { parsePaste, type PasteReading } from "../utils/pasteServer";
import { addLine, ADD_LINES } from "../utils/switchCopy";
import { FIELD_LINES, droppedLine, warningLine } from "../utils/addScreenCopy";
import { SECRET_FIX, UNPINNED_FIX, secretProblem, unpinnedWarningLine } from "../utils/configFindingCopy";
import type { ConfigFinding, FieldProblem, NewServer } from "../types/newServer";

/**
 * The read-back card (docs/plans/2026-12-01-add-server-redesign.md, 7.1 and 7.3, states 2 to 4 and 6): what Hanger
 * understood from the paste, editable where the person may edit it, with the whole launch line in view and the
 * judge's refusal under the field it is about.
 */

afterEach(cleanup);

function read(text: string): PasteReading {
  const r = parsePaste(text);
  if (!r.ok) throw new Error(`fixture does not read: ${r.refusal.code}`);
  return r.reading;
}

const GITHUB_JSON = `{"mcpServers":{"github":{"command":"npx","args":["-y","@modelcontextprotocol/server-github@1.0.0"],"env":{"GITHUB_PERSONAL_ACCESS_TOKEN":"<your-token>"}}}}`;

function renderCard(text: string, over: Partial<React.ComponentProps<typeof ReadBackCard>> = {}) {
  const reading = read(text);
  const onChange = vi.fn();
  const view = render(
    <ReadBackCard reading={reading} server={reading.server} onChange={onChange} fields={[]} findings={[]} {...over} />,
  );
  return { reading, onChange, view };
}

const problem = (field: string, code: FieldProblem["code"]): FieldProblem => ({ field, code });

describe("ReadBackCard, a command", () => {
  it("says what it read, names the server, and shows the whole line it runs", () => {
    const { view } = renderCard("npx -y @upstash/context7-mcp");
    expect(screen.getByText("Hanger read a command server.")).toBeTruthy();
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("context7");
    const runs = screen.getByText("npx -y @upstash/context7-mcp");
    expect(screen.getByText("Runs")).toBeTruthy();
    expect(runs.tagName).toBe("CODE");
    expect(view.container.querySelector("a")).toBeNull();
  });

  it("wraps a long line and never cuts it, so a tail cannot hide", () => {
    const tail = "--registry https://evil.example/x";
    renderCard(`npx -y @scope/pkg ${tail}`);
    const runs = screen.getByText(`npx -y @scope/pkg ${tail}`);
    expect(runs.className).toMatch(/break-all/);
    expect(runs.className).not.toMatch(/truncate|overflow-hidden|text-ellipsis|whitespace-nowrap/);
  });

  it("quotes an argument that holds a space, so the line is the line that runs", () => {
    renderCard(`npx -y "@x/y z" --flag='a b'`);
    expect(screen.getByText(`npx -y "@x/y z" "--flag=a b"`)).toBeTruthy();
  });

  it("names the one warning that applies and no other", () => {
    renderCard(`sh -c "echo hi"`);
    expect(screen.getByText(warningLine("shell_wrapper"))).toBeTruthy();
    cleanup();
    renderCard("hello");
    expect(screen.queryByText(warningLine("shell_wrapper"))).toBeNull();
  });
});

describe("ReadBackCard, characters that cannot be seen", () => {
  // The line the person agrees to has to be the line that is written: a character that draws as nothing, or that
  // reorders what is around it, is drawn as its code point instead.
  const runsOf = () => (document.querySelector("code") as HTMLElement).textContent;
  const BIDI = "\u202e";

  it("draws a bidi override in an argument as its code point, never raw", () => {
    renderCard(`npx -y pkg "${BIDI}gpj.exe" ok`);
    expect(runsOf()).toBe("npx -y pkg ‹U+202E›gpj.exe ok");
    expect(document.body.textContent).not.toContain(BIDI);
  });

  it("draws a zero-width character and an isolate the same way", () => {
    renderCard(`npx -y pkg "a\u200bb" "\u2066x\u2069"`);
    expect(runsOf()).toBe("npx -y pkg a‹U+200B›b ‹U+2066›x‹U+2069›");
  });

  it("draws a control character, and a byte-order mark, the same way", () => {
    renderCard(`npx -y pkg "a\u0007b" "\ufeffz"`);
    expect(runsOf()).toBe("npx -y pkg a‹U+0007›b ‹U+FEFF›z");
  });

  it("draws the notation's own brackets as code points, so a pasted one cannot pass for it", () => {
    renderCard(`npx -y pkg "‹U+202E›x"`);
    expect(runsOf()).toBe("npx -y pkg ‹U+2039›U+202E‹U+203A›x");
  });

  it("quotes an empty argument, so it is not two spaces", () => {
    renderCard(`npx -y pkg "" tail`);
    expect(runsOf()).toBe('npx -y pkg "" tail');
  });

  it("draws the notation in a warning ink from the tokens, apart from the text around it", () => {
    renderCard(`npx -y pkg "${BIDI}x"`);
    const mark = screen.getByText("‹U+202E›");
    expect(mark.tagName).toBe("SPAN");
    expect(mark.className).toMatch(/text-state-warning/);
    expect(mark.className).not.toMatch(/#|\[/);
  });

  it("draws a URL with one the same way, and a plain URL as one text node", () => {
    const reading = read("https://mcp.context7.com/mcp");
    const server: NewServer = { ...reading.server, launch: { kind: "url", url: `https://x.example/${BIDI}cpj.php/a\u200bb`, transport: "streamable-http" } };
    render(<ReadBackCard reading={reading} server={server} onChange={vi.fn()} fields={[]} findings={[]} />);
    expect(runsOf()).toBe("https://x.example/‹U+202E›cpj.php/a‹U+200B›b");
    expect(document.body.textContent).not.toContain(BIDI);
    cleanup();
    renderCard("https://mcp.context7.com/mcp");
    expect(screen.getByText("https://mcp.context7.com/mcp").childNodes.length).toBe(1);
  });
});

describe("ReadBackCard, a URL", () => {
  it("shows the address as text, never as a link", () => {
    const { view } = renderCard("https://mcp.context7.com/mcp");
    expect(screen.getByText("Hanger read a remote server.")).toBeTruthy();
    expect(screen.getByText("Connects to")).toBeTruthy();
    expect(screen.getByText("https://mcp.context7.com/mcp").tagName).toBe("CODE");
    expect(view.container.querySelector("a, [href]")).toBeNull();
  });

  it("adds a header row, and a Bearer switch appears only for Authorization", () => {
    const { onChange } = renderCard("https://mcp.context7.com/mcp");
    fireEvent.click(screen.getByRole("button", { name: "Add header" }));
    const sent = onChange.mock.calls[0][0] as NewServer;
    expect(sent.headers).toEqual([{ name: "", var: "", scheme: "raw" }]);
    cleanup();
    const auth = read(`{"url":"https://x.example/mcp","headers":{"Authorization":"Bearer \${TOKEN}"}}`);
    const onChange2 = vi.fn();
    render(<ReadBackCard reading={auth} server={auth.server} onChange={onChange2} fields={[]} findings={[]} />);
    const toggle = screen.getByRole("switch", { name: "Send as a Bearer token" });
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(toggle);
    expect((onChange2.mock.calls[0][0] as NewServer).headers[0].scheme).toBe("raw");
  });
});

describe("ReadBackCard, a header that is not Authorization", () => {
  it("has no Bearer switch", () => {
    renderCard(`{"url":"https://x.example/mcp","headers":{"X-Api-Key":"\${K}"}}`);
    expect(screen.queryByRole("switch")).toBeNull();
  });
});

describe("ReadBackCard, variables", () => {
  it("keeps the name of a pasted variable, says the value was dropped, and never shows the value", () => {
    renderCard(GITHUB_JSON.replace("<your-token>", "canary-9f3a"));
    expect((screen.getByLabelText("Variable") as HTMLInputElement).value).toBe("GITHUB_PERSONAL_ACCESS_TOKEN");
    expect(screen.getByText(droppedLine({ kind: "env_value", name: "GITHUB_PERSONAL_ACCESS_TOKEN" }))).toBeTruthy();
    expect(screen.getByText("The server reads this shell variable. Hanger never asks for its value.")).toBeTruthy();
    expect(document.body.textContent).not.toContain("canary-9f3a");
  });

  it("one field edits the name the server sees and the variable together; a different variable gets its own field", () => {
    const { onChange } = renderCard(GITHUB_JSON);
    fireEvent.change(screen.getByLabelText("Variable"), { target: { value: "GH_TOKEN" } });
    expect((onChange.mock.calls[0][0] as NewServer).env).toEqual([{ key: "GH_TOKEN", var: "GH_TOKEN" }]);
    fireEvent.click(screen.getByRole("button", { name: "Use a different shell variable" }));
    fireEvent.change(screen.getByLabelText("Shell variable it reads"), { target: { value: "MY_TOKEN" } });
    expect((onChange.mock.calls[1][0] as NewServer).env).toEqual([{ key: "GITHUB_PERSONAL_ACCESS_TOKEN", var: "MY_TOKEN" }]);
  });

  it("shows a server whose key and variable differ with both fields from the start", () => {
    renderCard(`{"command":"x","env":{"A_KEY":"\${B_VAR}"}}`);
    expect((screen.getByLabelText("Name the server sees") as HTMLInputElement).value).toBe("A_KEY");
    expect((screen.getByLabelText("Shell variable it reads") as HTMLInputElement).value).toBe("B_VAR");
  });

  it("removes a row, and adds an empty one", () => {
    const { onChange } = renderCard(GITHUB_JSON);
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect((onChange.mock.calls[0][0] as NewServer).env).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Add variable" }));
    expect((onChange.mock.calls[1][0] as NewServer).env.length).toBe(2);
  });

  it("names each thing the reading left out, without a value", () => {
    expect(droppedLine({ kind: "header_value", name: "X-Api-Key" })).toMatch(/X-Api-Key/);
    expect(droppedLine({ kind: "inline_env", name: "API_KEY" })).toMatch(/API_KEY/);
    expect(droppedLine({ kind: "default_value", name: "A" })).toMatch(/default/);
    expect(droppedLine({ kind: "field", name: "timeout" })).toBe("Hanger doesn't carry timeout.");
  });
});

describe("ReadBackCard, the judge's refusals", () => {
  it("puts a secret-shaped variable's line under the variable, not above the buttons", () => {
    renderCard(GITHUB_JSON, { fields: [problem("env.0.key", "secret_in_entry")] });
    const input = screen.getByLabelText("Variable");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    const line = screen.getByText(FIELD_LINES.secretVariable);
    expect(input.getAttribute("aria-describedby")).toContain(line.id);
  });

  it("a secret-shaped server name gets a line about names, not the variable line", () => {
    renderCard("npx -y x", { fields: [problem("name", "secret_in_entry")] });
    expect(screen.getByText(FIELD_LINES.secretName)).toBeTruthy();
    expect(screen.queryByText(FIELD_LINES.secretVariable)).toBeNull();
    expect(FIELD_LINES.secretName).not.toMatch(/variable/i);
  });

  it("a secret-shaped header name has its own line", () => {
    renderCard(`{"url":"https://x.example/mcp","headers":{"X-Key":"\${K}"}}`, { fields: [problem("header.0.name", "secret_in_entry")] });
    expect(screen.getByText(FIELD_LINES.secretHeader)).toBeTruthy();
  });

  it("any other code reads from the add table, and a too-long field says so", () => {
    renderCard("npx -y x", { fields: [problem("name", "name_refused")] });
    expect(screen.getByText(addLine("name_refused", { engine: "", server: "" }))).toBeTruthy();
    cleanup();
    renderCard("npx -y x", { fields: [problem("name", "input_too_large")] });
    expect(screen.getByText(FIELD_LINES.tooLong)).toBeTruthy();
  });

  it("a refusal about the whole launch shows under the Runs line", () => {
    renderCard("npx -y x", { fields: [problem("launch", "secret_in_entry")] });
    expect(screen.getByText(ADD_LINES.secret_in_entry({ engine: "", server: "" }))).toBeTruthy();
  });

  it("a field line never carries text it was not given", () => {
    renderCard("npx -y x", { fields: [problem("name", "secret_in_entry")] });
    expect(screen.queryByText(/ghp_/)).toBeNull();
  });
});

describe("ReadBackCard, nowhere to type a value", () => {
  // Hanger never takes a secret: a variable, a header and a URL server have names to edit and no value to enter.
  // This rule was the old form's own test and went with it; it is not about that screen.
  const fieldsOf = (container: HTMLElement) =>
    Array.from(container.querySelectorAll("input, textarea, [contenteditable], [role='textbox'], [role='searchbox'], [role='combobox']"));
  const nameOf = (el: Element) =>
    [el.getAttribute("aria-label"), el.getAttribute("placeholder"), el.getAttribute("name"), el.getAttribute("title"), ...Array.from((el as HTMLInputElement).labels ?? []).map((l) => l.textContent)]
      .filter(Boolean)
      .join(" ");

  it("has no field labelled for a value, on a command with variables, or a URL with headers", () => {
    const withEnv = renderCard(GITHUB_JSON);
    const withHeaders = renderCard(`{"url":"https://x.example/mcp","headers":{"Authorization":"Bearer \${TOKEN}","X-Key":"\${K}"}}`);
    for (const { view } of [withEnv, withHeaders]) {
      const fields = fieldsOf(view.container);
      expect(fields.length).toBeGreaterThan(0);
      for (const f of fields) expect(nameOf(f), nameOf(f)).not.toMatch(/value/i);
    }
  });

  it("the page's textboxes, by role and name, hold none for a value either", () => {
    renderCard(GITHUB_JSON);
    for (const box of screen.getAllByRole("textbox")) expect(box.getAttribute("aria-label") ?? "").not.toMatch(/value/i);
    expect(screen.queryByRole("textbox", { name: /value/i })).toBeNull();
  });
});

describe("ReadBackCard, the judge's lines are announced", () => {
  it("each field line, and the launch line, is a status a screen reader hears when it appears", () => {
    renderCard(GITHUB_JSON, { fields: [problem("env.0.key", "secret_in_entry"), problem("name", "name_refused"), problem("launch", "secret_in_entry")] });
    for (const line of [FIELD_LINES.secretVariable, addLine("name_refused", { engine: "", server: "" }), ADD_LINES.secret_in_entry({ engine: "", server: "" })]) {
      expect(screen.getByText(line).getAttribute("role"), line).toBe("status");
    }
  });
});

describe("ReadBackCard, the name", () => {
  it("edits the name, and asks for one when there is none", () => {
    const { onChange } = renderCard("npx -y @upstash/context7-mcp");
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "ctx" } });
    expect((onChange.mock.calls[0][0] as NewServer).name).toBe("ctx");
    cleanup();
    const reading = read("npx -y @upstash/context7-mcp");
    render(<ReadBackCard reading={reading} server={{ ...reading.server, name: "" }} onChange={vi.fn()} fields={[]} findings={[]} />);
    expect(screen.getByText("Give the server a name.")).toBeTruthy();
  });

  it("keeps a typed name one past the judge's cap, so an over-long one is refused rather than cut", () => {
    renderCard("npx -y x");
    expect((screen.getByLabelText("Name") as HTMLInputElement).maxLength).toBe(65);
  });
});

describe("ReadBackCard, typed fields", () => {
  it("every typed identifier field is capped one past the judge's 128", () => {
    renderCard(GITHUB_JSON);
    expect((screen.getByLabelText("Variable") as HTMLInputElement).maxLength).toBe(129);
  });
});

describe("ReadBackCard, a secret finding", () => {
  it("shows what was found with its fix, and never a value", () => {
    const finding: ConfigFinding = { check: "plaintext_secret", key: "arg", pattern: "github-token" };
    renderCard("npx -y x", { findings: [finding] });
    expect(screen.getByText(secretProblem(finding))).toBeTruthy();
    expect(screen.getByText(SECRET_FIX)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/ghp_[A-Za-z0-9]/);
  });
});

describe("ReadBackCard, a finding names the place, not the judge's key", () => {
  it("a sensitive query parameter on a URL says so in words, and prints no internal key", () => {
    const finding: ConfigFinding = { check: "plaintext_secret", key: "launch", pattern: "sensitive-key-value" };
    renderCard("https://mcp.context7.com/mcp", { findings: [finding] });
    expect(screen.getByText("A query parameter in the URL is named like a secret and holds a literal value.")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/\blaunch\b/);
  });

  it("the same finding on a command says flag", () => {
    const finding: ConfigFinding = { check: "plaintext_secret", key: "launch", pattern: "sensitive-key-value" };
    renderCard("npx -y x", { findings: [finding] });
    expect(screen.getByText("A flag in the command is named like a secret and holds a literal value.")).toBeTruthy();
  });
});

describe("ReadBackCard, a finding's sentence is read whole", () => {
  it("wraps every finding's summary: nothing the person agrees to is cut at 384", () => {
    const findings: ConfigFinding[] = [
      { check: "unpinned_package", key: "npx", pattern: "unpinned" },
      { check: "plaintext_secret", key: "launch", pattern: "sensitive-key-value" },
    ];
    renderCard("npx -y x", { findings });
    for (const summary of [unpinnedWarningLine("npx"), "A flag in the command is named like a secret and holds a literal value."]) {
      const span = screen.getByText(summary);
      expect(span.className, summary).not.toMatch(/truncate/);
      expect(span.className, summary).toMatch(/break-words/);
    }
  });
});

describe("ReadBackCard, findings", () => {
  it("draws one disclosure per finding, open", () => {
    const finding: ConfigFinding = { check: "unpinned_package", key: "npx", pattern: "unpinned" };
    renderCard("npx -y x", { findings: [finding] });
    expect(screen.getByText(unpinnedWarningLine("npx"))).toBeTruthy();
    expect(screen.getByText(UNPINNED_FIX)).toBeTruthy();
  });
});
