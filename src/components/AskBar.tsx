import { useCallback, useEffect, useRef, useState } from "react";
import { AskBarView, type AskHistory } from "./AskBarView";
import type { ModelLists } from "./ModelPicker";
import type { AskHost } from "./AgentReference";
import { useAgentRun } from "../hooks/useAgentRun";
import type { Subject, ThreadSummary } from "../types/agent";
import { liveAiKeysApi, type AiProvider } from "../utils/aiKeysClient";
import { isMac } from "../utils/platform";
import { askAllSuggestions, askSuggestions, type AskContext } from "../utils/askSuggestions";
import { captureAsk } from "../askTelemetry";
import { screenNameFor } from "../utils/screenName";

/**
 * The floating Ask bar (plan R1 to R15, docs/plans/2026-11-30-floating-ask-plan.md): `AskBarView` wired to
 * `useAgentRun`. Mounted once in the app shell and never unmounted by a navigation, so the thread and a live run
 * survive a visit to Settings: `hidden` only stops it drawing and answering keys. It owns whether the card is
 * open, the keys (Cmd+J toggles, Cmd+N is a new chat, Esc collapses) and the press-outside collapse. None of
 * them stops a run; only unmounting does.
 */

export interface AskBarProps extends Omit<AskHost, "subjectName"> {
  /** Settings and the Design system page: nothing is drawn and no key is answered, but the thread is kept. */
  hidden: boolean;
  /** The screen the bar sits on; a change collapses the card. */
  navKey: string;
  /** A change opens the bar and focuses the field (the palette's routes). */
  focusRequest: number;
  context: AskContext;
  /** Read when a question is sent, not before: a row clicked while an answer streams does not move that run. */
  subject: Subject;
  /** What the question is about, for the card's header line. */
  subjectName: string;
  /** Told whenever the bar is full screen (open and expanded), so the shell can give it the inspector's column too. */
  onFullChange?: (full: boolean) => void;
  /** The left sidebar is open, so while full screen it lists the history and the header's clock steps aside. */
  historyInSidebar?: boolean;
  /** The history for the sidebar to draw: set while full screen with `historyInSidebar`, `null` otherwise. */
  onHistoryChange?: (history: AskHistory | null) => void;
}

// A press inside any of these is not a press outside the bar: a menu's portal, the model picker's popover (a dialog, so no
// role names it; it marks itself), and the approval band wherever it is drawn.
const KEEP_OPEN = '[data-radix-popper-content-wrapper], [role="menu"], [data-model-picker], [data-testid="proposal-band"]';
// An open menu, the model picker or the search palette answers Esc itself; the bar must not take it first.
const OWNS_ESC = '[role="menu"], [data-model-picker], [cmdk-root]';
// Full screen leaves the icon rail beside it. A click on a rail button resolves the surface even when it lands on the
// screen the person is already on, where no change of `navKey` would.
const RAIL = '[data-testid="icon-rail"] button';

export default function AskBar({ hidden, navKey, focusRequest, context, subject, subjectName, onFullChange, historyInSidebar = false, onHistoryChange, ...host }: AskBarProps) {
  const run = useAgentRun();
  const [open, setOpen] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [question, setQuestion] = useState("");
  const [threads, setThreads] = useState<ThreadSummary[]>([]);
  const [pickFailed, setPickFailed] = useState(false);
  const [threadFailed, setThreadFailed] = useState(false);
  // Each keyed vendor's models, asked when the model menu first opens and kept for the session. A vendor absent here is
  // drawn as loading. shortcut: a key replaced in Settings keeps the old list until the app restarts; the list is only
  // names, and a pick of one the new key lacks is replaced by the backend at the next run.
  const [models, setModels] = useState<ModelLists>({});
  const modelsAsked = useRef(new Set<AiProvider>());
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const surfaceRef = useRef<HTMLDivElement>(null);
  // What the window-level handlers read: they are bound once per `hidden`, so they cannot close over state.
  const openRef = useRef(open);
  openRef.current = open;
  const expandedRef = useRef(expanded);
  expandedRef.current = expanded;
  const subjectRef = useRef(subject);
  subjectRef.current = subject;
  const newThreadRef = useRef(run.newThread);
  newThreadRef.current = run.newThread;
  const lastSent = useRef("");
  const navKeyRef = useRef(navKey);
  navKeyRef.current = navKey;

  const focusField = () => fieldRef.current?.focus();
  // The one way the card opens, so the event fires once however many handlers hear the same act.
  const openBar = (surface: "pill" | "shortcut" | "palette") => {
    if (!openRef.current) {
      openRef.current = true;
      captureAsk("ask_opened", { surface, screen: screenNameFor(navKeyRef.current) });
    }
    setOpen(true);
  };
  const changeExpanded = (next: boolean) => {
    captureAsk("ask_expanded", { full_screen: next });
    setExpanded(next);
  };
  const collapse = () => {
    setOpen(false);
    setExpanded(false);
    if (document.activeElement === fieldRef.current) fieldRef.current?.blur();
  };

  useEffect(() => {
    if (hidden) return;
    const onKeyDown = (e: KeyboardEvent) => {
      // Ctrl+J and Ctrl+N are text-navigation keys in a field on macOS, so there only Command counts.
      const mod = (isMac() ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey;
      const k = e.key.toLowerCase();
      if (mod && k === "j") {
        e.preventDefault();
        if (!openRef.current) {
          openBar("shortcut");
          focusField();
        } else if (document.activeElement === fieldRef.current) collapse();
        else focusField();
      } else if (mod && k === "n") {
        e.preventDefault();
        // While a run is live this only opens the bar and focuses the field: nothing is cleared.
        newThreadRef.current();
        setThreadFailed(false);
        openBar("shortcut");
        focusField();
      } else if (e.key === "Escape" && openRef.current && !e.defaultPrevented && !document.querySelector(OWNS_ESC)) {
        // Taken in the capture phase so the inspector's Esc (App.tsx), which skips a handled event, never also fires.
        // Full screen steps back to the card first; a second Esc collapses it.
        e.preventDefault();
        if (expandedRef.current) changeExpanded(false);
        else collapse();
      }
    };
    const onPointerDown = (e: PointerEvent) => {
      const t = e.target;
      // Full screen covers the column and the window's drag region is outside it: a press there is not a dismissal.
      if (!openRef.current || expandedRef.current || !(t instanceof Element) || surfaceRef.current?.contains(t) || t.closest(KEEP_OPEN)) return;
      collapse();
    };
    // A click, not a press: the rail's own handler still runs and a keyboard activation counts. Nothing is cancelled.
    const onClick = (e: MouseEvent) => {
      if (expandedRef.current && openRef.current && e.target instanceof Element && e.target.closest(RAIL)) collapse();
    };
    window.addEventListener("keydown", onKeyDown, true);
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("click", onClick, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("click", onClick, true);
    };
  }, [hidden]);

  // A change of screen collapses the card; a run in flight is not touched. The first render is not a change.
  // The setup (a login shell) is not asked until the card first opens, so nobody who never opens the bar pays for
  // one; after that it is asked again when the bar comes back from Settings, whatever the last answer was (a key
  // may have been saved there), and on a change of screen only when the last answer was no key, a failure or still
  // pending (a selected provider does not change by moving about). Nothing asks while hidden.
  const { listThreads, live, startError, refreshSetup, setup } = run;
  // A failed or pending setup is `null` (useAgentRun sets both together).
  const unsettled = setup === null || setup.selected === null;
  const askedSetup = useRef(false);
  const seen = useRef({ navKey, hidden });
  useEffect(() => {
    const prev = seen.current;
    seen.current = { navKey, hidden };
    if (prev.navKey !== navKey) collapse();
    if (!hidden && askedSetup.current && (prev.hidden || (prev.navKey !== navKey && unsettled))) void refreshSetup();
  }, [navKey, hidden]);

  useEffect(() => {
    if (!open || hidden || askedSetup.current) return;
    askedSetup.current = true;
    void refreshSetup();
  }, [open, hidden, refreshSetup]);

  const full = open && expanded && !hidden;
  useEffect(() => {
    onFullChange?.(full);
  }, [full, onFullChange]);
  useEffect(() => () => onFullChange?.(false), [onFullChange]);
  // One load handler for the header menu and the sidebar's rows; the ref keeps what the sidebar holds stable.
  const openThread = (id: string) => {
    setThreadFailed(false);
    run.openThread(id).then(
      () => openBar("pill"),
      () => setThreadFailed(true),
    );
  };
  const openThreadRef = useRef(openThread);
  openThreadRef.current = openThread;
  const openFromSidebar = useCallback((id: string) => openThreadRef.current(id), []);
  const listedInSidebar = full && historyInSidebar;
  useEffect(() => {
    onHistoryChange?.(listedInSidebar ? { threads, currentId: run.threadId, disabled: live, onOpen: openFromSidebar } : null);
  }, [listedInSidebar, threads, run.threadId, live, onHistoryChange, openFromSidebar]);
  useEffect(() => () => onHistoryChange?.(null), [onHistoryChange]);
  // A click on Expand or Collapse leaves focus on that button; put the caret back in the field.
  useEffect(() => {
    if (open) focusField();
  }, [expanded]);

  const seenFocus = useRef(focusRequest);
  useEffect(() => {
    if (seenFocus.current === focusRequest) return;
    seenFocus.current = focusRequest;
    openBar("palette");
    focusField();
  }, [focusRequest]);

  // The history is asked for when the card opens and when a run ends (a finished run is a thread's newest turn).
  useEffect(() => {
    if (!open || hidden) return;
    let current = true;
    listThreads()
      .then((t) => current && setThreads(t))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [open, hidden, live, listThreads]);

  // A start the backend refused leaves no turn behind, so the question goes back in the field to be edited and sent.
  useEffect(() => {
    if (startError !== null) setQuestion((q) => (q === "" ? lastSent.current : q));
    // The setup line a refused start names is already on screen once the setup is asked again.
    if (startError === "no_key" || startError === "settings_unreadable") void refreshSetup();
  }, [startError, refreshSetup]);

  const send = (text: string, retry = false) => {
    if (live) return;
    // The view hands over the text alone, so a suggestion is told by matching one; a typed question that is
    // word for word a suggestion reads as one.
    const suggested = askAllSuggestions(context).some((s) => s.text === text);
    captureAsk("ask_sent", {
      provider: run.setup?.selected ?? undefined,
      source: retry ? "retry" : suggested ? "suggestion" : "typed",
      earlier_turns: run.turns.length,
      full_screen: open && expanded,
    });
    lastSent.current = text;
    setThreadFailed(false);
    setQuestion("");
    openBar("pill");
    void run.ask(text, subjectRef.current);
  };

  // One call per keyed vendor, in parallel. A refused or unreadable list is asked again on the next open.
  const loadModels = () => {
    for (const { provider, state } of run.setup?.providers ?? []) {
      if (state === "none" || modelsAsked.current.has(provider)) continue;
      modelsAsked.current.add(provider);
      setModels((m) => ({ ...m, [provider]: "loading" }));
      liveAiKeysApi
        .listModels(provider)
        .then((choices) => choices ?? "failed", () => "failed" as const)
        .then((list) => {
          if (list === "failed") modelsAsked.current.delete(provider);
          setModels((m) => ({ ...m, [provider]: list }));
        });
    }
  };
  // The vendor first, then the model, each only when it changes; either refusal is the one pick-failed line.
  const pick = async (provider: AiProvider, model: string) => {
    setPickFailed(false);
    const { setup } = run;
    try {
      // While Auto is chosen the vendor is written even when it is the one Auto resolved to: that write is the pick.
      if (setup?.auto || provider !== setup?.selected) await run.pickProvider(provider);
      if (model !== setup?.providers.find((p) => p.provider === provider)?.model) await run.pickModel(provider, model);
    } catch {
      setPickFailed(true);
    }
  };

  // Picking Auto again while Auto is chosen writes nothing.
  const pickAuto = async () => {
    if (run.setup?.auto) return;
    setPickFailed(false);
    try {
      await run.pickProvider("auto");
    } catch {
      setPickFailed(true);
    }
  };

  if (hidden) return null;
  const lastTurn = run.turns.length > 0 ? run.turns[run.turns.length - 1] : null;

  return (
    <AskBarView
      {...host}
      open={open}
      expanded={expanded}
      subjectName={subjectName}
      setup={run.setup}
      setupFailed={run.setupFailed}
      settingsUnreadable={run.settingsUnreadable}
      pickFailed={pickFailed}
      threadFailed={threadFailed}
      turns={run.turns}
      startError={run.startError}
      question={question}
      suggestions={askSuggestions(context)}
      allSuggestions={askAllSuggestions(context)}
      threads={threads}
      fieldRef={fieldRef}
      surfaceRef={surfaceRef}
      onOpen={() => openBar("pill")}
      onQuestion={setQuestion}
      onSend={send}
      onStop={() => void run.stop()}
      onNewChat={() => {
        setThreadFailed(false);
        run.newThread();
        focusField();
      }}
      onToggleExpand={() => changeExpanded(!expanded)}
      onOpenThread={openThread}
      historyInSidebar={historyInSidebar}
      onPick={(provider, model) => void pick(provider, model)}
      onAuto={() => void pickAuto()}
      onModels={loadModels}
      models={models}
      onRetry={() => lastTurn && send(lastTurn.question, true)}
      onCopied={() => captureAsk("ask_answer_copied", {})}
      onCheckAgain={() => void refreshSetup()}
    />
  );
}
