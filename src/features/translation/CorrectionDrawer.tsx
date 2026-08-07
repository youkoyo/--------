import { useEffect, useState } from "react";

import type { GlossaryEntry, OcrBox, PageCorrection } from "../../lib/domain";

export interface CorrectionDrawerProps {
  open: boolean;
  box: OcrBox | null;
  correction?: PageCorrection;
  glossary: readonly GlossaryEntry[];
  onClose: () => void;
  onSave: (input: { source: string; target: string }) => Promise<void> | void;
  onAddGlossary: (input: { source: string; target: string }) => Promise<void> | void;
}

function messageFor(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

export function CorrectionDrawer({
  open,
  box,
  correction,
  glossary,
  onClose,
  onSave,
  onAddGlossary,
}: CorrectionDrawerProps) {
  const [target, setTarget] = useState(correction?.target ?? "");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTarget(correction?.target ?? "");
    setError(null);
  }, [box?.id, correction?.target]);

  if (!open) return null;

  if (box === null) {
    return (
      <aside className="translation-drawer" aria-label="翻译校对">
        <p>选择一个文字框以开始校对。</p>
        <button type="button" onClick={onClose}>关闭校对</button>
      </aside>
    );
  }

  const input = { source: box.text, target: target.trim() };
  const canSave = input.target.length > 0 && !saving;

  async function save() {
    if (!canSave) return;
    setSaving(true);
    setError(null);
    try {
      await onSave(input);
    } catch (err) {
      setError(messageFor(err));
    } finally {
      setSaving(false);
    }
  }

  async function addGlossary() {
    if (!canSave) return;
    setSaving(true);
    setError(null);
    try {
      await onAddGlossary(input);
    } catch (err) {
      setError(messageFor(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <aside className="translation-drawer" aria-label="翻译校对">
      <header>
        <h2>翻译校对</h2>
        <button type="button" onClick={onClose}>关闭校对</button>
      </header>
      <dl>
        <div><dt>原文</dt><dd>{box.text}</dd></div>
        <div><dt>OCR 置信度</dt><dd>{Math.round(box.confidence * 100)}%</dd></div>
        <div><dt>机器译文</dt><dd>翻译服务待配置</dd></div>
      </dl>
      <label>
        最终译文
        <textarea aria-label="最终译文" value={target} onChange={(event) => setTarget(event.target.value)} />
      </label>
      {error !== null && <p role="alert">{error}</p>}
      <div className="translation-drawer-actions">
        <button type="button" disabled={!canSave} onClick={() => void save()}>
          保存校对
        </button>
        <button type="button" disabled={!canSave} onClick={() => void addGlossary()}>
          加入术语表
        </button>
      </div>
      <section aria-label="本作术语表">
        <h3>本作术语表</h3>
        {glossary.length === 0 ? (
          <p>尚无术语。</p>
        ) : (
          <ul>
            {glossary.map((entry) => <li key={entry.id}>{entry.source} → {entry.target}</li>)}
          </ul>
        )}
      </section>
    </aside>
  );
}
