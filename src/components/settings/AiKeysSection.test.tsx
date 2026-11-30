// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor, within, act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import AiKeysSection from "./AiKeysSection";
import { AI_KEYS_LEAD } from "../../utils/aiKeysCopy";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// Not key-shaped on purpose: a `sk-` look-alike would trip gitleaks.
const SENTINEL = "SENTINEL_NOT_A_KEY_4f9c2d1e";

type State = "keychain" | "shell" | "none";
const PROVIDERS = ["anthropic", "openai", "gemini"] as const;
const NAMES = { anthropic: "Anthropic", openai: "OpenAI", gemini: "Gemini" } as const;

// Node 26 leaves `localStorage` undefined under happy-dom, so a recording stand-in is installed:
// an assertion on an absent global could never fail.
const localWrites: string[] = [];
const fakeLocalStorage = {
  length: 0,
  clear: () => {},
  getItem: () => null,
  key: () => null,
  removeItem: () => {},
  setItem: (k: string, v: string) => {
    localWrites.push(`${k}=${v}`);
  },
};

let states: Record<(typeof PROVIDERS)[number], State>;
let handlers: Record<string, (args: any) => unknown>;

const MODELS = {
  anthropic: { models: ["claude-haiku-4-5", "claude-sonnet-4-5"], selected: "claude-haiku-4-5" },
  openai: { models: ["gpt-5-mini", "gpt-5"], selected: "gpt-5-mini" },
  gemini: { models: ["gemini-2.5-flash", "gemini-2.5-pro"], selected: "gemini-2.5-flash" },
};

beforeEach(() => {
  localWrites.length = 0;
  vi.stubGlobal("localStorage", fakeLocalStorage);
  sessionStorage.clear();
  states = { anthropic: "keychain", openai: "shell", gemini: "none" };
  handlers = {
    get_ai_key_status: () => PROVIDERS.map((provider) => ({ provider, state: states[provider] })),
    set_ai_key: (a) => {
      states[a.provider as (typeof PROVIDERS)[number]] = "keychain";
      return null;
    },
    clear_ai_key: (a) => {
      states[a.provider as (typeof PROVIDERS)[number]] = "none";
      return null;
    },
    list_ai_models: (a) => MODELS[a.provider as (typeof PROVIDERS)[number]],
    set_ai_model: () => null,
  };
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) => {
    const h = handlers[cmd];
    if (!h) throw "no_such_command";
    return h(args);
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter((c) => c[0] === cmd).map((c) => c[1]);
const group = async (provider: keyof typeof NAMES) => within(await screen.findByRole("group", { name: NAMES[provider] }));
const field = (g: ReturnType<typeof within>, provider: keyof typeof NAMES) =>
  g.getByLabelText(`${NAMES[provider]} API key`) as HTMLInputElement;

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((a, b) => {
    resolve = a;
    reject = b;
  });
  return { promise, resolve, reject };
}

describe("AiKeysSection layout", () => {
  it("draws the lead and one group per provider, Anthropic then OpenAI then Gemini, each reachable by its name", async () => {
    render(<AiKeysSection />);
    expect(screen.getByRole("heading", { name: "AI keys" })).toBeTruthy();
    expect(screen.getByText(AI_KEYS_LEAD)).toBeTruthy();
    // Signed (naming round A10, widened by A11), spelled out here so a changed constant cannot pass itself.
    const sends = screen.getByText(
      "The Agent sends your question, what it reads from Hanger to answer it, and the chat's recent earlier questions and answers to the provider you pick.",
    );
    expect(sends.parentElement).toBe(screen.getByText(AI_KEYS_LEAD).parentElement);
    const groups = PROVIDERS.map((p) => screen.getByRole("group", { name: NAMES[p] }));
    expect(screen.getAllByRole("group")).toEqual(groups);
    await screen.findByText("Saved in your Keychain.");
  });

  it("gives each key field its accessible name, a placeholder, and no way to be read back or remembered", async () => {
    render(<AiKeysSection />);
    for (const p of PROVIDERS) {
      const input = field(await group(p), p);
      expect(input.type).toBe("password");
      expect(input.getAttribute("autocomplete")).toBe("off");
      expect(input.getAttribute("spellcheck")).toBe("false");
      expect(input.hasAttribute("name")).toBe(false);
      expect(input.getAttribute("placeholder")).toBe("Paste a key");
      expect(input.value).toBe("");
    }
  });

  it("states where each key comes from, in the signed words", async () => {
    render(<AiKeysSection />);
    expect(await (await group("anthropic")).findByText("Saved in your Keychain.")).toBeTruthy();
    expect(await (await group("openai")).findByText("Found in your shell profile. A key saved here takes priority.")).toBeTruthy();
    expect(await (await group("gemini")).findByText("No key saved.")).toBeTruthy();
  });

  it("draws no state line while the status is still being asked", async () => {
    const pending = deferred<unknown>();
    handlers.get_ai_key_status = () => pending.promise;
    render(<AiKeysSection />);
    await act(async () => {});
    expect(screen.queryByText("Saved in your Keychain.")).toBeNull();
    expect(screen.queryByText("No key saved.")).toBeNull();
    expect(screen.queryByText("Hanger couldn't check your keys.")).toBeNull();
    await act(async () => {
      pending.resolve(PROVIDERS.map((provider) => ({ provider, state: states[provider] })));
    });
    expect(await screen.findByText("Saved in your Keychain.")).toBeTruthy();
  });

  it.each([
    ["rejects", () => Promise.reject("boom")],
    ["answers with something that is not a status", () => null],
    ["leaves a provider out", () => [{ provider: "anthropic", state: "none" }]],
    ["names a state this build does not know", () => PROVIDERS.map((provider) => ({ provider, state: "vault" }))],
  ])("says it could not check the keys when the status %s, and still lets a key be saved", async (_, reply) => {
    handlers.get_ai_key_status = reply as () => unknown;
    render(<AiKeysSection />);
    expect(await screen.findByText("Hanger couldn't check your keys.")).toBeTruthy();
    expect(screen.queryByText("No key saved.")).toBeNull();
    expect(screen.queryByRole("combobox")).toBeNull();
    for (const p of PROVIDERS) expect(field(await group(p), p)).toBeTruthy();
  });
});

describe("AiKeysSection save", () => {
  it("empties the field on the same tick as the call, keeps the key out of the page and every store, and sends it once to set_ai_key", async () => {
    const warn = vi.spyOn(console, "warn");
    const log = vi.spyOn(console, "log");
    const error = vi.spyOn(console, "error");
    const pending = deferred<null>();
    handlers.set_ai_key = () => pending.promise;
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    const input = field(g, "gemini");
    fireEvent.change(input, { target: { value: SENTINEL } });
    expect(input.value).toBe(SENTINEL);

    fireEvent.click(g.getByRole("button", { name: "Save" }));

    // The call has not settled: the field is already empty and the button says so.
    expect(input.value).toBe("");
    expect(g.getByRole("button", { name: "Saving…" })).toBeTruthy();
    expect(calls("set_ai_key")).toEqual([{ provider: "gemini", key: SENTINEL }]);
    expect(document.body.innerHTML).not.toContain(SENTINEL);
    expect(document.body.textContent).not.toContain(SENTINEL);

    states.gemini = "keychain";
    await act(async () => {
      pending.resolve(null);
    });
    expect(await g.findByText("Saved.")).toBeTruthy();
    expect(await g.findByText("Saved in your Keychain.")).toBeTruthy();
    expect(input.value).toBe("");
    expect(document.body.innerHTML).not.toContain(SENTINEL);
    expect(localWrites).toEqual([]);
    expect(sessionStorage.length).toBe(0);
    // No other command carried it, and nothing was logged with it.
    const others = vi.mocked(invoke).mock.calls.filter((c) => c[0] !== "set_ai_key");
    expect(JSON.stringify(others)).not.toContain(SENTINEL);
    for (const spy of [warn, log, error]) expect(JSON.stringify(spy.mock.calls)).not.toContain(SENTINEL);
    warn.mockRestore();
    log.mockRestore();
    error.mockRestore();
  });

  it("saves on Enter in the field as well as on the button", async () => {
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    const input = field(g, "gemini");
    fireEvent.change(input, { target: { value: SENTINEL } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(calls("set_ai_key")).toEqual([{ provider: "gemini", key: SENTINEL }]);
    expect(input.value).toBe("");
    expect(await g.findByText("Saved.")).toBeTruthy();
  });

  it.each([
    ["empty_key", "Paste a key first."],
    ["key_too_long", "That's too long to be a key."],
    ["keychain_unavailable", "Hanger couldn't reach the Keychain."],
    ["unknown_provider", "Hanger couldn't save that key."],
    ["something_new", "Hanger couldn't save that key."],
  ])("a save refused with %s shows its line and still empties the field", async (code, line) => {
    handlers.set_ai_key = () => Promise.reject(code);
    render(<AiKeysSection />);
    const g = await group("openai");
    await g.findByText("Found in your shell profile. A key saved here takes priority.");
    const input = field(g, "openai");
    fireEvent.change(input, { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    expect(input.value).toBe("");
    expect(await g.findByText(line)).toBeTruthy();
    expect(g.queryByText("Saved.")).toBeNull();
    expect(g.getByRole("button", { name: "Save" })).toBeTruthy();
    expect(document.body.innerHTML).not.toContain(SENTINEL);
    expect(localWrites).toEqual([]);
    expect(sessionStorage.length).toBe(0);
  });

  it("a rejection that is not a code, such as an Error, is the general line, and its text is never shown", async () => {
    handlers.set_ai_key = () => Promise.reject(new Error(`leaky ${SENTINEL}`));
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    fireEvent.change(field(g, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    expect(await g.findByText("Hanger couldn't save that key.")).toBeTruthy();
    expect(document.body.innerHTML).not.toContain(SENTINEL);
  });

  it("an empty Save goes to the backend, which says the key is empty", async () => {
    handlers.set_ai_key = () => Promise.reject("empty_key");
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    expect(await g.findByText("Paste a key first.")).toBeTruthy();
    expect(calls("set_ai_key")).toEqual([{ provider: "gemini", key: "" }]);
  });

  it("replaces the last result with the next action's", async () => {
    handlers.set_ai_key = vi.fn().mockRejectedValueOnce("empty_key").mockResolvedValue(null) as never;
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await g.findByText("Paste a key first.");
    fireEvent.change(field(g, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    expect(await g.findByText("Saved.")).toBeTruthy();
    expect(g.queryByText("Paste a key first.")).toBeNull();
  });

  it("returns focus to the key field once a save settles, whether it worked or was refused", async () => {
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    const input = field(g, "gemini");
    fireEvent.change(input, { target: { value: SENTINEL } });
    g.getByRole("button", { name: "Save" }).focus();
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await g.findByText("Saved.");
    expect(document.activeElement).toBe(input);

    handlers.set_ai_key = () => Promise.reject("keychain_unavailable");
    fireEvent.change(input, { target: { value: SENTINEL } });
    g.getByRole("button", { name: "Save" }).focus();
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await g.findByText("Hanger couldn't reach the Keychain.");
    expect(document.activeElement).toBe(input);
  });
});

describe("AiKeysSection remove", () => {
  it("offers Remove only for a key in the Keychain", async () => {
    render(<AiKeysSection />);
    await screen.findByText("Saved in your Keychain.");
    expect((await group("anthropic")).getByRole("button", { name: "Remove" })).toBeTruthy();
    expect((await group("openai")).queryByRole("button", { name: "Remove" })).toBeNull();
    expect((await group("gemini")).queryByRole("button", { name: "Remove" })).toBeNull();
    expect(screen.getAllByRole("button", { name: "Save" })).toHaveLength(3);
  });

  it("removes at once, with no confirmation, says so, and drops the model row", async () => {
    render(<AiKeysSection />);
    const g = await group("anthropic");
    await g.findByText("Saved in your Keychain.");
    await g.findByRole("combobox", { name: "Model" });
    fireEvent.click(g.getByRole("button", { name: "Remove" }));
    expect(calls("clear_ai_key")).toEqual([{ provider: "anthropic" }]);
    expect(await g.findByText("Removed.")).toBeTruthy();
    expect(await g.findByText("No key saved.")).toBeTruthy();
    expect(g.queryByRole("button", { name: "Remove" })).toBeNull();
    expect(g.queryByRole("combobox")).toBeNull();
  });

  it("shows only the last act's line on a row: Save then Remove says Removed alone, Remove then Save says Saved alone", async () => {
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    fireEvent.change(field(g, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await g.findByText("Saved.");
    fireEvent.click(await g.findByRole("button", { name: "Remove" }));
    await g.findByText("Removed.");
    expect(g.queryByText("Saved.")).toBeNull();
    fireEvent.change(field(g, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await g.findByText("Saved.");
    expect(g.queryByText("Removed.")).toBeNull();
  });

  it("keeps each provider's own line: each row's line follows its own act, and another row's act never changes it", async () => {
    render(<AiKeysSection />);
    const gem = await group("gemini");
    await gem.findByText("No key saved.");
    fireEvent.change(field(gem, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(gem.getByRole("button", { name: "Save" }));
    await gem.findByText("Saved.");
    const ant = await group("anthropic");
    fireEvent.click(await ant.findByRole("button", { name: "Remove" }));
    await ant.findByText("Removed.");
    // Gemini's row still carries its own line, and Anthropic's act put none of its own there.
    expect(gem.getByText("Saved.")).toBeTruthy();
    expect(gem.queryByText("Removed.")).toBeNull();
    // Anthropic's own Save then gives its row the Saved line, in place of its Removed, and leaves Gemini's alone.
    fireEvent.change(field(ant, "anthropic"), { target: { value: SENTINEL } });
    fireEvent.click(ant.getByRole("button", { name: "Save" }));
    await ant.findByText("Saved.");
    expect(ant.queryByText("Removed.")).toBeNull();
    expect(gem.getByText("Saved.")).toBeTruthy();
    expect(gem.queryByText("Removed.")).toBeNull();
  });

  it("returns focus to the key field after a remove, since the Remove button it was on is gone", async () => {
    render(<AiKeysSection />);
    const g = await group("anthropic");
    await g.findByText("Saved in your Keychain.");
    g.getByRole("button", { name: "Remove" }).focus();
    fireEvent.click(g.getByRole("button", { name: "Remove" }));
    await g.findByText("No key saved.");
    expect(g.queryByRole("button", { name: "Remove" })).toBeNull();
    expect(document.activeElement).toBe(field(g, "anthropic"));
  });

  it("asks for the models again after a remove, because a shell key may still be there and the list was fetched with the Keychain one", async () => {
    handlers.clear_ai_key = (a) => {
      states[a.provider as (typeof PROVIDERS)[number]] = "shell";
      return null;
    };
    render(<AiKeysSection />);
    const g = await group("anthropic");
    await g.findByRole("combobox", { name: "Model" });
    expect(calls("list_ai_models").filter((c: any) => c.provider === "anthropic")).toHaveLength(1);
    fireEvent.click(g.getByRole("button", { name: "Remove" }));
    await g.findByText("Found in your shell profile. A key saved here takes priority.");
    await waitFor(() => expect(calls("list_ai_models").filter((c: any) => c.provider === "anthropic")).toHaveLength(2));
    expect(await g.findByRole("combobox", { name: "Model" })).toBeTruthy();
  });

  it("says Hanger couldn't remove the key when the Keychain refuses", async () => {
    handlers.clear_ai_key = () => Promise.reject("keychain_unavailable");
    render(<AiKeysSection />);
    const g = await group("anthropic");
    await g.findByText("Saved in your Keychain.");
    fireEvent.click(g.getByRole("button", { name: "Remove" }));
    expect(await g.findByText("Hanger couldn't remove that key.")).toBeTruthy();
    expect(g.getByText("Saved in your Keychain.")).toBeTruthy();
  });
});

describe("AiKeysSection model", () => {
  it("shows the model row only for a provider that has a key, whatever its source", async () => {
    render(<AiKeysSection />);
    await screen.findByText("No key saved.");
    expect(await (await group("anthropic")).findByRole("combobox", { name: "Model" })).toBeTruthy();
    expect(await (await group("openai")).findByRole("combobox", { name: "Model" })).toBeTruthy();
    expect((await group("gemini")).queryByRole("combobox")).toBeNull();
    expect((await group("gemini")).queryByText("Model")).toBeNull();
    expect(calls("list_ai_models")).toEqual([{ provider: "anthropic" }, { provider: "openai" }]);
  });

  it("says what the model is for and lists the provider's models with the selected one chosen", async () => {
    render(<AiKeysSection />);
    const g = await group("openai");
    const select = (await g.findByRole("combobox", { name: "Model" })) as HTMLSelectElement;
    expect(g.getByText("The Agent runs this model from OpenAI.")).toBeTruthy();
    expect([...select.options].map((o) => o.textContent)).toEqual(["gpt-5-mini", "gpt-5"]);
    expect(select.value).toBe("gpt-5-mini");
  });

  it("says the models are loading until the list arrives", async () => {
    const pending = deferred<unknown>();
    handlers.list_ai_models = () => pending.promise;
    render(<AiKeysSection />);
    const g = await group("anthropic");
    expect(await g.findByText("Loading models…")).toBeTruthy();
    expect(g.queryByRole("combobox")).toBeNull();
    await act(async () => {
      pending.resolve(MODELS.anthropic);
    });
    expect(await g.findByRole("combobox", { name: "Model" })).toBeTruthy();
    expect(g.queryByText("Loading models…")).toBeNull();
  });

  it("writes a pick through set_ai_model", async () => {
    render(<AiKeysSection />);
    const g = await group("anthropic");
    const select = (await g.findByRole("combobox", { name: "Model" })) as HTMLSelectElement;
    fireEvent.change(select, { target: { value: "claude-sonnet-4-5" } });
    expect(calls("set_ai_model")).toEqual([{ provider: "anthropic", model: "claude-sonnet-4-5" }]);
    await waitFor(() => expect(select.value).toBe("claude-sonnet-4-5"));
    expect(g.queryByText("Hanger couldn't save that model.")).toBeNull();
  });

  it("says so and puts the old pick back when set_ai_model refuses", async () => {
    handlers.set_ai_model = () => Promise.reject("invalid_model");
    render(<AiKeysSection />);
    const g = await group("anthropic");
    const select = (await g.findByRole("combobox", { name: "Model" })) as HTMLSelectElement;
    fireEvent.change(select, { target: { value: "claude-sonnet-4-5" } });
    expect(await g.findByText("Hanger couldn't save that model.")).toBeTruthy();
    expect(select.value).toBe("claude-haiku-4-5");
  });

  it("names the provider when its models cannot be loaded, and offers no list", async () => {
    handlers.list_ai_models = () => Promise.reject("authentication_failed");
    render(<AiKeysSection />);
    expect(await (await group("anthropic")).findByText("Hanger couldn't load Anthropic's models.")).toBeTruthy();
    expect(await (await group("openai")).findByText("Hanger couldn't load OpenAI's models.")).toBeTruthy();
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("treats a list reply of the wrong shape as a failed load", async () => {
    handlers.list_ai_models = () => ({ models: "gpt-5", selected: null });
    render(<AiKeysSection />);
    expect(await (await group("openai")).findByText("Hanger couldn't load OpenAI's models.")).toBeTruthy();
  });

  it("says the provider listed no usable models when the list is empty", async () => {
    handlers.list_ai_models = () => ({ models: [], selected: null });
    render(<AiKeysSection />);
    expect(await (await group("anthropic")).findByText("Anthropic listed no models Hanger can use.")).toBeTruthy();
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("draws no pick when the backend has chosen none, rather than showing the first model as chosen", async () => {
    handlers.list_ai_models = () => ({ models: ["gpt-5", "gpt-5-nano"], selected: null });
    render(<AiKeysSection />);
    const select = (await (await group("openai")).findByRole("combobox", { name: "Model" })) as HTMLSelectElement;
    expect(select.value).toBe("");
    expect(select.selectedOptions[0]?.textContent).toBe("");
  });

  it("asks for the models again after a key is saved", async () => {
    render(<AiKeysSection />);
    const g = await group("gemini");
    await g.findByText("No key saved.");
    expect(calls("list_ai_models")).toHaveLength(2);
    fireEvent.change(field(g, "gemini"), { target: { value: SENTINEL } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    expect(await g.findByRole("combobox", { name: "Model" })).toBeTruthy();
    expect(calls("list_ai_models")).toContainEqual({ provider: "gemini" });
  });

  it("renders a model id as text, never as markup", async () => {
    handlers.list_ai_models = () => ({ models: ["<img src=x onerror=boom>"], selected: "<img src=x onerror=boom>" });
    render(<AiKeysSection />);
    const select = (await (await group("anthropic")).findByRole("combobox", { name: "Model" })) as HTMLSelectElement;
    expect(select.querySelector("img")).toBeNull();
    expect(select.options[0].textContent).toBe("<img src=x onerror=boom>");
  });
});
