import { useCallback, useEffect, useId, useRef, useState } from "react";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { miniBtnClass } from "../miniButton";
import { captureAsk } from "../../askTelemetry";
import { captionClass } from "../typeRoles";
import {
  AI_PROVIDERS,
  liveAiKeysApi,
  type AiKeysApi,
  type AiProvider,
  type KeyState,
  type KeyStatus,
  type ModelChoices,
} from "../../utils/aiKeysClient";
import {
  AI_KEYS_LEAD,
  AI_KEYS_SENDS,
  KEY_FIELD_PLACEHOLDER,
  KEY_STATE_LINES,
  MODELS_LOADING,
  MODEL_LABEL,
  MODEL_SAVE_FAILED,
  PROVIDER_NAMES,
  REMOVED_LINE,
  REMOVE_FAILED,
  REMOVE_LABEL,
  SAVED_LINE,
  SAVE_LABEL,
  SAVING_LABEL,
  STATUS_UNREADABLE,
  keyFieldLabel,
  modelLine,
  modelsEmptyLine,
  modelsFailedLine,
  saveFailedLine,
} from "../../utils/aiKeysCopy";

const fieldClass =
  "w-44 h-[26px] px-2.5 rounded-control border border-line-2 bg-page text-small text-ink-1 font-sans placeholder:text-ink-3";
const selectClass =
  "h-[26px] max-w-56 px-2 rounded-control border border-line-2 bg-page text-small text-ink-1 font-mono cursor-pointer";

type Result = { text: string; failed: boolean };
type Models = "loading" | "failed" | ModelChoices;

/** One provider: its state, a write-only key field and, once a key exists, its model. The key
 *  lives in the field's own value alone: it is read at the click, the field is emptied on the
 *  same tick, and only the call's argument holds it after that. */
function ProviderGroup({
  provider,
  state,
  api,
  onChanged,
}: {
  provider: AiProvider;
  state: KeyState | null;
  api: AiKeysApi;
  onChanged: () => void;
}) {
  const name = PROVIDER_NAMES[provider];
  const keyRef = useRef<HTMLInputElement>(null);
  const modelId = useId();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<Result | null>(null);
  const [models, setModels] = useState<Models>("loading");
  const [modelResult, setModelResult] = useState<string | null>(null);
  // Bumped by a saved or removed key: neither need change `state` (a key that replaces another; a shell key behind a removed Keychain one), yet the list was fetched with the old key.
  const [reload, setReload] = useState(0);
  const hasKey = state === "keychain" || state === "shell";

  useEffect(() => {
    if (!hasKey) return;
    let live = true;
    setModels("loading");
    setModelResult(null);
    api
      .listModels(provider)
      .then((choices) => live && setModels(choices ?? "failed"))
      .catch(() => live && setModels("failed"));
    return () => {
      live = false;
    };
  }, [api, provider, hasKey, reload]);

  const save = async () => {
    const field = keyRef.current;
    if (!field || busy) return;
    const key = field.value;
    field.value = "";
    setBusy(true);
    setResult(null);
    try {
      await api.setKey(provider, key);
      captureAsk("ai_key_saved", { provider });
      setResult({ text: SAVED_LINE, failed: false });
      setReload((n) => n + 1);
      onChanged();
    } catch (error) {
      setResult({ text: saveFailedLine(error), failed: true });
    } finally {
      setBusy(false);
      // A disabled Save drops focus; the field is where the next key goes.
      keyRef.current?.focus();
    }
  };

  const remove = async () => {
    setResult(null);
    try {
      await api.clearKey(provider);
      captureAsk("ai_key_removed", { provider });
      setResult({ text: REMOVED_LINE, failed: false });
      setReload((n) => n + 1);
      onChanged();
      // The Remove button unmounts when the state flips; keep focus in the row.
      keyRef.current?.focus();
    } catch {
      setResult({ text: REMOVE_FAILED, failed: true });
    }
  };

  const pick = async (model: string) => {
    if (typeof models === "string") return;
    const before = models;
    setModelResult(null);
    setModels({ ...models, selected: model });
    try {
      await api.setModel(provider, model);
      captureAsk("ai_model_picked", { provider, model });
    } catch {
      setModels(before);
      setModelResult(MODEL_SAVE_FAILED);
    }
  };

  const choices = typeof models === "string" ? null : models;

  return (
    <SettingsGroup title={name}>
      <SettingsRow
        label={state ? KEY_STATE_LINES[state] : ""}
        below={
          result && (
            <p role="status" className={result.failed ? "font-sans text-small text-state-danger leading-caption" : captionClass}>
              {result.text}
            </p>
          )
        }
      >
        <div className="flex flex-wrap items-center justify-end gap-1.5">
          <input
            ref={keyRef}
            type="password"
            autoComplete="off"
            spellCheck={false}
            aria-label={keyFieldLabel(provider)}
            placeholder={KEY_FIELD_PLACEHOLDER}
            onKeyDown={(e) => e.key === "Enter" && save()}
            className={fieldClass}
          />
          <button type="button" disabled={busy} onClick={save} className={miniBtnClass}>
            {busy ? SAVING_LABEL : SAVE_LABEL}
          </button>
          {state === "keychain" && (
            <button type="button" disabled={busy} onClick={remove} className={miniBtnClass}>
              {REMOVE_LABEL}
            </button>
          )}
        </div>
      </SettingsRow>
      {hasKey && (
        <SettingsRow
          label={MODEL_LABEL}
          description={modelLine(provider)}
          htmlFor={choices && choices.models.length > 0 ? modelId : undefined}
          below={modelResult && <p role="status" className="font-sans text-small text-state-danger leading-caption">{modelResult}</p>}
        >
          {models === "loading" ? (
            <span className={captionClass}>{MODELS_LOADING}</span>
          ) : models === "failed" ? (
            <span className={captionClass}>{modelsFailedLine(provider)}</span>
          ) : models.models.length === 0 ? (
            <span className={captionClass}>{modelsEmptyLine(provider)}</span>
          ) : (
            <select
              id={modelId}
              value={models.selected ?? ""}
              onChange={(e) => pick(e.target.value)}
              className={selectClass}
            >
              {/* No pick yet: an empty option holds the blank, so the first model is not shown as chosen. */}
              {models.selected === null && <option value="" disabled hidden />}
              {models.models.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          )}
        </SettingsRow>
      )}
    </SettingsGroup>
  );
}

/** The section over an injected api, so the Design system page can draw it from fixtures with no IPC. */
export function AiKeysSectionView({ api }: { api: AiKeysApi }) {
  // `undefined` while the status is being asked: pending is not a finding, so no line is drawn.
  const [status, setStatus] = useState<KeyStatus | null | undefined>(undefined);

  const refresh = useCallback(() => {
    api
      .status()
      .then(setStatus)
      .catch(() => setStatus(null));
  }, [api]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  return (
    <SettingsSection title="AI keys">
      <div className="flex flex-col gap-1.5">
        <p className={captionClass}>{AI_KEYS_LEAD}</p>
        <p className={captionClass}>{AI_KEYS_SENDS}</p>
        {status === null && <p className={captionClass}>{STATUS_UNREADABLE}</p>}
      </div>
      {AI_PROVIDERS.map((provider) => (
        <ProviderGroup
          key={provider}
          provider={provider}
          state={status ? status[provider] : null}
          api={api}
          onChanged={refresh}
        />
      ))}
    </SettingsSection>
  );
}

export default function AiKeysSection() {
  return <AiKeysSectionView api={liveAiKeysApi} />;
}
