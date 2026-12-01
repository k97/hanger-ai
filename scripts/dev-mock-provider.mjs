// A stand-in for the three model providers, for a screenshot run of the Agent
// screen on a machine with no key. Dev only: nothing in a release build reads it.
//
//   node scripts/dev-mock-provider.mjs [port]      (or: bun scripts/dev-mock-provider.mjs)
//   HANGER_AI_MOCK_PROVIDER=http://127.0.0.1:8788 bun run tauri dev
//
// It binds 127.0.0.1 only, takes no dependency, and logs one line per request
// (method, path, status; never a header or a body). The shapes are the ones
// src-tauri/src/agent/wire/{anthropic,openai,gemini}.rs parse; their fixtures in
// src-tauri/tests/agent_wire_tests.rs say where each came from. Every model id,
// call id and token figure here is invented.
//
// Gemini's `:streamGenerateContent` gets the same whole JSON reply as `:generateContent`. It sends no event stream,
// so a run that asked for one reads the body whole and shows no preview.
//
// What it does, whichever provider asks:
//   - no key (the provider's auth header missing or empty): 401, that provider's error shape
//   - the newest user message (the question being asked, not a replayed one or a tool result) mentions "refuse": that provider's refusal shape
//   - the newest user message mentions "long" (a fourteen-paragraph answer), "shorten" (an answer
//     over the 16,000-character cap), "slow" (the reply is held 12 s) or "busy" (a 503 with the
//     provider's own status and message; Hanger retries it once, then shows it)
//   - otherwise turn one calls `list_engines`, and once a tool result is in the
//     request the next turn calls `submit_answer` with one text block that says
//     how many earlier turns the request carried ("Earlier turns seen: N"), so a
//     follow-up in a thread is visibly remembered. N is the user messages in the
//     request minus the new question; a tool result is not a turn.
//   - "contract" in the newest user message (an opt-in mode: today's prompt asks for text blocks inside
//     `submit_answer`, so no real model is known to answer this way, see docs/TODO.md T49): the same tool call, then the final reply is prose
//     (the sentence above) plus a references-only `submit_answer` (one engine, codex), the contract
//     of docs/plans/2026-12-01-ask-streaming-and-ai-elements.md section 4
//   - "nudge": the reply after the tool result is prose and no call, so Hanger nudges, and the one
//     after the nudge is the "contract" reply
//   - "skills" mode: the question asks to find one ("Find a skill for terraform", "search for skills about pdf"; a
//     question that only mentions skills does not). Turn one calls `search_skills` with the word after
//     for/about/to, or the question's last word, which is always a word the person typed, since Hanger refuses any
//     other. Once the result is in, the answer says how many results it held, or why the search was not available
//     (the `reason` code in the result). It never calls a propose tool in this mode.
//   - "install" in skills mode: the question asks to find a skill and to install it ("Find a skill for pdf and install it").
//     Turn one searches, turn two calls `propose_install_skill` with the first `result_id` the search returned (which
//     only that run's own host tool can have minted), and turn three answers whether the proposal was filed. The
//     install waits in Hanger's window for approval; nothing here installs.
//   The default keeps the old shape (one text block inside `submit_answer`) so that stays covered.
// Apart from `search_skills` and `propose_install_skill` in skills mode it never produces any other tool name. In
// particular it files no other write proposal: every other propose_* tool takes ids only Hanger's own tools can give
// it (an engine id and a server key, a saved preset), so a mock run shows no proposal frame for them.

import http from "node:http";

const port = Number(process.argv[2] ?? 8788);
if (!Number.isInteger(port) || port < 0 || port > 65535) {
  console.error(`dev-mock-provider: "${process.argv[2]}" is not a port`);
  process.exit(2);
}

const answer = (earlier, ask = "") => {
  const first = `This is a mock answer. Earlier turns seen: ${earlier}.`;
  // "long": fourteen paragraphs, enough to overflow the card (the scroll-to-bottom pill).
  // "shorten": over the 16,000-character cap, so Hanger cuts it and says so.
  const para = (i) => `Paragraph ${i}. This is mock text that stands in for a long answer about the engines on this Mac, so the card has something to scroll.`;
  if (ask.includes("shorten")) return { blocks: [{ kind: "text", text: [first, ...Array.from({ length: 140 }, (_, i) => para(i + 1).repeat(1))].join("\n\n") }] };
  if (ask.includes("long")) return { blocks: [{ kind: "text", text: [first, ...Array.from({ length: 14 }, (_, i) => para(i + 1))].join("\n\n") }] };
  return { blocks: [{ kind: "text", text: first }] };
};

// ---- the three providers ------------------------------------------------------------------
// `history` finds the conversation in a request body; `result` is what a tool result looks
// like in it; `isTurn` says whether one history entry is a person's message (not a tool
// result, which Anthropic and Gemini also send as a user entry); `models`, `calls`, `refusal` and `denied` build the replies.

const providers = {
  anthropic: {
    header: "x-api-key",
    history: (b) => b.messages,
    result: '"tool_result"',
    isTurn: (m) => m.role === "user" && !JSON.stringify(m.content).includes('"tool_result"'),
    models: () => ({
      data: [
        { id: "claude-mock-haiku-1", created_at: "2026-09-21T00:00:00Z", display_name: "Claude Mock Haiku (mock)", type: "model" },
        { id: "claude-mock-opus-1", created_at: "2026-08-01T00:00:00Z", display_name: "Claude Mock Opus (mock)", type: "model" },
      ],
      has_more: false,
    }),
    calls: (name, args) => ({
      id: "msg_mock", type: "message", role: "assistant",
      content: [{ type: "tool_use", id: `call_${name}`, name, input: args }],
      stop_reason: "tool_use", usage: { input_tokens: 100, output_tokens: 20 },
    }),
    says: (text) => ({
      id: "msg_mock", type: "message", role: "assistant", content: [{ type: "text", text }],
      stop_reason: "end_turn", usage: { input_tokens: 100, output_tokens: 20 },
    }),
    callsWithText: (text, name, args) => ({
      id: "msg_mock", type: "message", role: "assistant",
      content: [{ type: "text", text }, { type: "tool_use", id: `call_${name}`, name, input: args }],
      stop_reason: "tool_use", usage: { input_tokens: 100, output_tokens: 20 },
    }),
    refusal: () => ({
      id: "msg_mock", type: "message", role: "assistant", content: [], stop_reason: "refusal",
      stop_details: { type: "refusal", category: "mock", explanation: "mock refusal" },
      usage: { input_tokens: 12, output_tokens: 0 },
    }),
    denied: () => ({ type: "error", error: { type: "authentication_error", message: "mock: no x-api-key" }, request_id: "req_mock" }),
  },
  openai: {
    header: "authorization",
    history: (b) => b.input,
    result: '"function_call_output"',
    isTurn: (m) => m.role === "user",
    models: () => ({
      object: "list",
      data: [
        { id: "gpt-mock-mini", object: "model", created: 1790000000, owned_by: "mock" },
        { id: "gpt-mock-1", object: "model", created: 1780000000, owned_by: "mock" },
      ],
    }),
    calls: (name, args) => ({
      id: "resp_mock", status: "completed",
      output: [{ id: `fc_${name}`, call_id: `call_${name}`, type: "function_call", name, arguments: JSON.stringify(args), status: "completed" }],
      usage: { input_tokens: 100, output_tokens: 20, total_tokens: 120 },
    }),
    says: (text) => ({
      id: "resp_mock", status: "completed",
      output: [{ id: "msg_mock", type: "message", role: "assistant", content: [{ type: "output_text", text }] }],
      usage: { input_tokens: 100, output_tokens: 20, total_tokens: 120 },
    }),
    callsWithText: (text, name, args) => ({
      id: "resp_mock", status: "completed",
      output: [
        { id: "msg_mock", type: "message", role: "assistant", content: [{ type: "output_text", text }] },
        { id: `fc_${name}`, call_id: `call_${name}`, type: "function_call", name, arguments: JSON.stringify(args), status: "completed" },
      ],
      usage: { input_tokens: 100, output_tokens: 20, total_tokens: 120 },
    }),
    refusal: () => ({
      id: "resp_mock", status: "completed",
      output: [{ id: "msg_mock", type: "message", role: "assistant", content: [{ type: "refusal", refusal: "mock refusal" }] }],
      usage: { input_tokens: 12, output_tokens: 0, total_tokens: 12 },
    }),
    denied: () => ({ error: { message: "mock: no bearer key", type: "invalid_request_error", code: "invalid_api_key" } }),
  },
  gemini: {
    header: "x-goog-api-key",
    history: (b) => b.contents,
    result: '"functionResponse"',
    isTurn: (m) => m.role === "user" && !JSON.stringify(m.parts).includes('"functionResponse"'),
    models: () => ({
      models: [
        { name: "models/gemini-mock-flash", displayName: "Gemini Mock Flash (mock)", supportedGenerationMethods: ["generateContent", "countTokens"] },
        { name: "models/gemini-mock-pro", displayName: "Gemini Mock Pro (mock)", supportedGenerationMethods: ["generateContent", "countTokens"] },
      ],
    }),
    calls: (name, args) => ({
      candidates: [{ content: { role: "model", parts: [{ functionCall: { id: `call_${name}`, name, args } }] }, finishReason: "STOP", index: 0 }],
      usageMetadata: { promptTokenCount: 100, candidatesTokenCount: 20, totalTokenCount: 120 },
    }),
    says: (text) => ({
      candidates: [{ content: { role: "model", parts: [{ text }] }, finishReason: "STOP", index: 0 }],
      usageMetadata: { promptTokenCount: 100, candidatesTokenCount: 20, totalTokenCount: 120 },
    }),
    callsWithText: (text, name, args) => ({
      candidates: [{ content: { role: "model", parts: [{ text }, { functionCall: { id: `call_${name}`, name, args } }] }, finishReason: "STOP", index: 0 }],
      usageMetadata: { promptTokenCount: 100, candidatesTokenCount: 20, totalTokenCount: 120 },
    }),
    refusal: () => ({ promptFeedback: { blockReason: "SAFETY", safetyRatings: [] }, usageMetadata: { promptTokenCount: 12, totalTokenCount: 12 } }),
    denied: () => ({ error: { code: 401, message: "mock: no x-goog-api-key", status: "UNAUTHENTICATED" } }),
  },
};

// ---- skills mode ----------------------------------------------------------------------------

/** Each provider's text of one user message. */
const textOf = (provider, m) =>
  provider === "gemini" ? (m.parts ?? []).map((x) => x.text ?? "").join("") : typeof m.content === "string" ? m.content : (m.content ?? []).map((x) => x.text ?? "").join("");

/** "find ... skill(s)", in the question alone (the subject line before the blank line is not the person's). */
const asksForSkills = (question) => /\b(find|search for|look for)\b[^.?!\n]*\bskills?\b/i.test(question);

/** The word to search for: after for/about/to, else the question's last word, with the joiners trimmed off its ends. */
function skillWords(question) {
  const m = question.match(/\bskills?\s+(?:for|about|to)\s+([A-Za-z0-9+#._-]+)/i) ?? question.match(/([A-Za-z0-9+#._-]+)[^A-Za-z0-9+#._-]*$/);
  return (m?.[1] ?? "skills").replace(/^[._-]+|[._-]+$/g, "");
}

/** What the answer says of the search result that is now in the history. */
function skillAnswer(history) {
  const flat = JSON.stringify(history);
  const found = (flat.match(/result_id/g) ?? []).length;
  const why = flat.match(/reason\\+":\\+"([a-z_]+)/)?.[1];
  const text = found === 0 && why ? `This is a mock answer. Searching for skills wasn't available (${why}).` : `This is a mock answer. The search found ${found} skills.`;
  return { blocks: [{ kind: "text", text }] };
}

/** "find ... skill" and "install", in the question alone. */
const asksToInstall = (question) => asksForSkills(question) && /\binstall\b/i.test(question);

/** The first `result_id` a search result in the history carries (the history is JSON inside JSON, so its quotes are escaped). */
const firstResultId = (flat) => flat.match(/result_id\\+":\\+"([0-9a-f-]{36})/)?.[1];

/** The install flow's turns, by how many tool results the history holds. */
function installTurn(p, history) {
  const flat = JSON.stringify(history);
  const results = flat.split(p.result).length - 1;
  const id = firstResultId(flat);
  if (results === 0) return null;
  if (results === 1 && id) return p.calls("propose_install_skill", { result_id: id });
  if (results === 1) return p.calls("submit_answer", skillAnswer(history));
  const filed = flat.includes("expires_at_ms");
  return p.calls("submit_answer", { blocks: [{ kind: "text", text: filed ? "This is a mock answer. I asked to install it, and it is waiting for approval." : "This is a mock answer. The install was refused." }] });
}

// ---- routing --------------------------------------------------------------------------------

/** Which provider a request is for, and whether it is the model list. `/v1/models` is both
 *  Anthropic's and OpenAI's, so the auth header's name settles it (OpenAI's `authorization`,
 *  else Anthropic's); every other path belongs to one provider. */
function route(method, path, headers) {
  const list = method === "GET" && (path === "/v1/models" || path === "/v1beta/models");
  const generate = method === "POST" && (path === "/v1/messages" || path === "/v1/responses" || /^\/v1beta\/models\/[^/:]+:(?:generateContent|streamGenerateContent)$/.test(path));
  if (!list && !generate) return null;
  if (path.startsWith("/v1beta/")) return { provider: "gemini", list };
  if (path === "/v1/responses" || (list && "authorization" in headers)) return { provider: "openai", list };
  return { provider: "anthropic", list };
}

/** The key the request carries, "" when the header is missing or empty (a `Bearer ` prefix is not a key). */
function keyOf(provider, headers) {
  const raw = String(headers[providers[provider].header] ?? "").trim();
  return provider === "openai" ? raw.replace(/^Bearer\s*/i, "") : raw;
}

/** The person's messages in a request, oldest first: Hanger's nudge is a user entry too, and is not one. */
function personTurns(provider, body) {
  const p = providers[provider];
  const history = Array.isArray(p.history(body)) ? p.history(body) : [];
  return history.filter(p.isTurn).filter((m) => !JSON.stringify(m).includes("Plain text isn't an answer"));
}

/** The newest user message, lower-cased: what the keywords below look at. */
function asked(provider, body) {
  return JSON.stringify(personTurns(provider, body).at(-1) ?? "").toLowerCase();
}

function reply(provider, body) {
  const p = providers[provider];
  const history = Array.isArray(p.history(body)) ? p.history(body) : [];
  const turns = personTurns(provider, body);
  const ask = JSON.stringify(turns.at(-1) ?? "").toLowerCase();
  if (ask.includes("refuse")) return p.refusal();
  const answered = JSON.stringify(history).includes(p.result);
  const earlier = Math.max(0, turns.length - 1);
  const question = textOf(provider, turns.at(-1) ?? {}).split("\n\n").at(-1);
  if (asksToInstall(question)) return installTurn(p, history) ?? p.calls("search_skills", { query: skillWords(question) });
  if (asksForSkills(question)) return answered ? p.calls("submit_answer", skillAnswer(history)) : p.calls("search_skills", { query: skillWords(question) });
  if (ask.includes("contract") || ask.includes("nudge")) {
    const prose = `This is a mock answer. Earlier turns seen: ${earlier}.`;
    const final = () => p.callsWithText(prose, "submit_answer", { blocks: [{ kind: "engine", engine_id: "codex" }] });
    if (!answered) return p.calls("list_engines", {});
    if (!ask.includes("nudge")) return final();
    // Until Hanger's nudge is in the request the model only narrates.
    return JSON.stringify(history).includes("Call submit_answer") ? final() : p.says("Let me check what I found.");
  }
  return answered ? p.calls("submit_answer", answer(earlier, ask)) : p.calls("list_engines", {});
}

const server = http.createServer((req, res) => {
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", async () => {
    const path = new URL(req.url, "http://127.0.0.1").pathname;
    const routed = route(req.method, path, req.headers);
    let status = 404;
    let out = { error: "mock: no such endpoint" };
    if (routed) {
      const { provider, list } = routed;
      if (!keyOf(provider, req.headers)) {
        status = 401;
        out = providers[provider].denied();
      } else if (list) {
        status = 200;
        out = providers[provider].models();
      } else {
        let body = null;
        try {
          body = JSON.parse(Buffer.concat(chunks).toString("utf8"));
        } catch {}
        status = body && typeof body === "object" ? 200 : 400;
        out = status === 200 ? reply(provider, body) : { error: "mock: not JSON" };
        const ask = status === 200 ? asked(provider, body) : "";
        // "slow": hold the reply 12 s, so the card shows Stop while it works.
        if (ask.includes("slow")) await new Promise((done) => setTimeout(done, 12000));
        // "busy": a 503 in the shape the providers use, so the error state shows the provider's own text.
        if (ask.includes("busy")) {
          status = 503;
          out = { error: { code: 503, message: "mock: this model is busy right now", status: "UNAVAILABLE", type: "overloaded_error" } };
        }
      }
    }
    const text = JSON.stringify(out);
    res.writeHead(status, { "content-type": "application/json", "content-length": Buffer.byteLength(text) });
    res.end(text);
    console.log(`${req.method} ${path} ${status}`);
  });
});

server.listen(port, "127.0.0.1", () => console.log(`dev-mock-provider listening on http://127.0.0.1:${server.address().port}`));
