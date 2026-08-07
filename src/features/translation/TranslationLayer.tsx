import type { PageAnalysis, PageCorrection, PageTranslation } from "../../lib/domain";

export type TranslationDisplayMode = "original" | "bilingual" | "translated";

export interface TranslationLayerProps {
  analysis?: PageAnalysis;
  displayMode: TranslationDisplayMode;
  corrections: readonly PageCorrection[];
  translations?: readonly PageTranslation[];
  selectedBoxId: string | null;
  onSelect: (boxId: string) => void;
}

function boxStyle(
  polygon: ReadonlyArray<readonly [number, number]>,
  width: number,
  height: number,
): React.CSSProperties {
  const xs = polygon.map(([x]) => x);
  const ys = polygon.map(([, y]) => y);
  const left = Math.min(...xs);
  const top = Math.min(...ys);
  const right = Math.max(...xs);
  const bottom = Math.max(...ys);
  return {
    left: `${(left / width) * 100}%`,
    top: `${(top / height) * 100}%`,
    width: `${((right - left) / width) * 100}%`,
    height: `${((bottom - top) / height) * 100}%`,
  };
}

export function TranslationLayer({
  analysis,
  displayMode,
  corrections,
  translations = [],
  selectedBoxId,
  onSelect,
}: TranslationLayerProps) {
  if (analysis === undefined || displayMode === "original") return null;

  const correctionsByBox = new Map(corrections.map((correction) => [correction.boxId, correction]));
  const translationsByBox = new Map(translations.map((translation) => [translation.boxId, translation]));
  const entries = analysis.boxes
    .map((box) => {
      const manual = correctionsByBox.get(box.id)?.target.trim();
      const machine = translationsByBox.get(box.id);
      const translated = manual || (machine?.ocrSource === box.text ? machine.target.trim() : "");
      return { box, text: displayMode === "bilingual" ? box.text : translated };
    })
    .filter((entry): entry is { box: PageAnalysis["boxes"][number]; text: string } => Boolean(entry.text?.trim()));

  return (
    <div className="translation-layer" aria-label="翻译覆盖层">
      {entries.map(({ box, text }) => (
        <button
          key={box.id}
          type="button"
          className={box.id === selectedBoxId ? "translation-box is-selected" : "translation-box"}
          style={boxStyle(box.polygon, analysis.width, analysis.height)}
          aria-label={`校对文本：${box.text}`}
          onClick={() => onSelect(box.id)}
        >
          <span>{text}</span>
        </button>
      ))}
    </div>
  );
}
