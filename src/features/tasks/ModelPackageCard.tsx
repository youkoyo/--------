import type { ModelPackageSnapshot } from "../../lib/domain";

export interface ModelPackageCardProps {
  model: ModelPackageSnapshot;
  focused?: boolean;
  onQueue: (packageId: string) => void;
  onCancel: (packageId: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(bytes >= 100 * 1024 * 1024 ? 0 : 1)} MB`;
}

export function ModelPackageCard({ model, focused = false, onQueue, onCancel }: ModelPackageCardProps) {
  const percent = model.totalBytes === 0 ? 0 : Math.min(100, Math.round((model.downloadedBytes / model.totalBytes) * 100));
  return (
    <article className="model-package-card" data-focused={focused || undefined}>
      <div>
        <h3>{model.label}</h3>
        <p>{model.description}</p>
      </div>
      <p className="model-package-size">{formatBytes(model.totalBytes)}</p>
      {model.status === "downloading" && (
        <>
          <div className="model-download-progress" role="progressbar" aria-label={`${model.label} 下载进度`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
            <span style={{ width: `${percent}%` }} />
          </div>
          <p>{formatBytes(model.downloadedBytes)} / {formatBytes(model.totalBytes)} · {formatBytes(model.speedBytesPerSecond)}/s</p>
          <button type="button" onClick={() => onCancel(model.id)}>取消 {model.label}</button>
        </>
      )}
      {model.status === "queued" && <button type="button" disabled>等待中</button>}
      {model.status === "notInstalled" && <button type="button" onClick={() => onQueue(model.id)}>下载 {model.label}</button>}
      {model.status === "failed" && (
        <>
          <p role="alert">{model.error ?? "下载失败，请重试"}</p>
          <button type="button" onClick={() => onQueue(model.id)}>重试 {model.label}</button>
        </>
      )}
      {model.status === "installed" && <p className="model-installed">已安装</p>}
    </article>
  );
}
