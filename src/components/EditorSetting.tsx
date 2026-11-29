import type { DetectedEditor } from "./EditorPicker";

export interface EditorSettingProps {
  editors: DetectedEditor[];
  chosen: string | null;
  onChoose: (name: string) => void;
  onChooseOther: () => void;
}

const chosenClass =
  "h-[30px] px-3 rounded-pill border border-transparent bg-tint text-tint-ink font-medium text-small font-flex cursor-pointer transition-colors duration-nav ease-spring inline-flex items-center justify-center gap-1.5";
const unchosenClass =
  "h-[30px] px-3 rounded-pill border border-line-2 text-ink-2 text-small font-flex cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 inline-flex items-center justify-center gap-1.5";

/** The control alone: the chips, or "Choose an app…" when nothing was detected. The Editor
 *  row in Settings' General section supplies the label and the description around it. */
export default function EditorSetting({ editors, chosen, onChoose, onChooseOther }: EditorSettingProps) {
  return editors.length > 0 ? (
    <div className="flex gap-1.5 flex-wrap" role="group" aria-label="Editor">
      {editors.map((editor) => (
        <button
          key={editor.bundleId}
          type="button"
          aria-pressed={chosen === editor.name}
          onClick={() => onChoose(editor.name)}
          className={chosen === editor.name ? chosenClass : unchosenClass}
        >
          {editor.name}
        </button>
      ))}
    </div>
  ) : (
    <button type="button" onClick={onChooseOther} className={unchosenClass}>
      Choose an app…
    </button>
  );
}
