import { useCallback, useEffect, useState } from "react";

import type { ModelPackageSnapshot } from "../../lib/domain";
import { modelStore } from "../../lib/model-store";
import { ModelPackageCard } from "./ModelPackageCard";

export interface TaskCenterPageProps { focusPackageId?: string }

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function formatBytes(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(bytes >= 100 * 1024 * 1024 ? 0 : 1)} MB`;
}

export function TaskCenterPage({ focusPackageId }: TaskCenterPageProps) {
  const [packages, setPackages] = useState<ModelPackageSnapshot[]>([]);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(async () => {
    try {
      setPackages(await modelStore.listPackages());
      setError(null);
    } catch (nextError) {
      setError(errorMessage(nextError));
    }
  }, []);

  useEffect(() => {
    let active = true;
    const unsubscribe = modelStore.subscribe((snapshots) => {
      if (active) setPackages(snapshots);
    });
    void refresh();
    return () => {
      active = false;
      void unsubscribe.then((stop) => stop());
    };
  }, [refresh]);

  async function queue(packageId: string) {
    try {
      await modelStore.queuePackage(packageId);
      await refresh();
    } catch (nextError) {
      setError(errorMessage(nextError));
    }
  }

  async function cancel(packageId: string) {
    try {
      await modelStore.cancelPackage(packageId);
      await refresh();
    } catch (nextError) {
      setError(errorMessage(nextError));
    }
  }

  const downloaded = packages.reduce((sum, model) => sum + (model.status === "installed" ? model.totalBytes : model.downloadedBytes), 0);
  const total = packages.reduce((sum, model) => sum + model.totalBytes, 0);
  return (
    <section className="task-center">
      <header className="task-summary">
        <div>
          <p className="eyebrow">本地能力</p>
          <h2>下载与任务</h2>
          <p>本地 OCR 模型，不会上传漫画页面。</p>
        </div>
        <p>本地模型占用 {formatBytes(downloaded)} / {formatBytes(total)}</p>
      </header>
      {error !== null && <p role="alert">{error}</p>}
      <div className="model-recommendations" aria-label="推荐模型组合">
        <button type="button" onClick={() => void queue("japanese-ocr")}>日漫 OCR</button>
        <button type="button" onClick={() => void queue("korean-ocr")}>韩漫 OCR</button>
        <button type="button" onClick={() => void queue("english-ocr")}>欧美漫画 OCR</button>
      </div>
      <div className="model-package-grid">
        {packages.map((model) => <ModelPackageCard key={model.id} model={model} focused={model.id === focusPackageId} onQueue={(id) => void queue(id)} onCancel={(id) => void cancel(id)} />)}
      </div>
    </section>
  );
}
