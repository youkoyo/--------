import { FileArchive, FolderOpen } from "lucide-react";

export interface EmptyLibraryProps {
  importing: boolean;
  onImportFolder: () => void;
  onImportFile: () => void;
}

export function EmptyLibrary({ importing, onImportFolder, onImportFile }: EmptyLibraryProps) {
  return (
    <section className="empty-library" aria-labelledby="empty-library-title">
      <div className="empty-library-mark" aria-hidden="true">漫</div>
      <p className="eyebrow">本地优先 · 私密阅读</p>
      <h2 id="empty-library-title">开始你的漫画库</h2>
      <p>导入漫画后即可离线阅读，原始页面始终保留在你的电脑中。</p>
      <p className="empty-library-formats">支持图片文件夹、CBZ、ZIP 和 PDF</p>
      <div className="empty-library-actions">
        <button type="button" onClick={onImportFolder} disabled={importing}>
          <FolderOpen aria-hidden="true" size={18} />
          导入文件夹
        </button>
        <button type="button" onClick={onImportFile} disabled={importing}>
          <FileArchive aria-hidden="true" size={18} />
          导入 CBZ、ZIP 或 PDF
        </button>
      </div>
    </section>
  );
}
