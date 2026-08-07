import { useCallback, useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

import type { Comic } from "../../lib/domain";
import { libraryStore } from "../../lib/library-store";
import { ComicCard, type LibraryCardItem } from "./ComicCard";
import { EmptyLibrary } from "./EmptyLibrary";

export type LibraryFilter = "all" | "recent";

interface LibraryPageProps {
  onOpenComic?: (comic: Comic) => void;
  filter?: LibraryFilter;
}

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

const ARCHIVE_FILTERS = [
  { name: "漫画压缩包 / PDF", extensions: ["cbz", "zip", "pdf"] },
];

export function LibraryPage({ onOpenComic, filter = "all" }: LibraryPageProps) {
  const [items, setItems] = useState<LibraryCardItem[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);

  const loadLibrary = useCallback(async () => {
    const comics = await libraryStore.listComics();
    const progressResults = await Promise.allSettled(
      comics.map((comic) => libraryStore.getProgress(comic.id)),
    );
    setItems(comics.map((comic, index) => ({
      comic,
      progress: progressResults[index].status === "fulfilled"
        ? progressResults[index].value
        : undefined,
    })));
  }, []);

  useEffect(() => {
    void loadLibrary().catch((err) => setError(errorMessage(err)));
  }, [loadLibrary]);

  const importPath = useCallback(async (path: string) => {
    setImporting(true);
    setError(null);
    try {
      await libraryStore.importSource(path);
      await loadLibrary();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setImporting(false);
    }
  }, [loadLibrary]);

  const visibleItems = filter === "recent"
    ? items.filter((item) => item.progress !== undefined)
    : items;
  const continueItem = items
    .filter((item) => item.progress !== undefined)
    .sort((a, b) => (b.progress?.updatedAt ?? "").localeCompare(a.progress?.updatedAt ?? ""))[0];

  async function handleImportFolder() {
    try {
      const selected = await open({ directory: true, title: "选择漫画文件夹" });
      if (selected === null) return; // 用户取消：不显示错误
      await importPath(selected as string);
    } catch (err) {
      setError(errorMessage(err));
      setImporting(false);
    }
  }

  async function handleImportFile() {
    try {
      const selected = await open({
        directory: false,
        multiple: false,
        filters: ARCHIVE_FILTERS,
        title: "选择 CBZ/ZIP 或 PDF",
      });
      if (selected === null) return;
      await importPath(selected as string);
    } catch (err) {
      setError(errorMessage(err));
      setImporting(false);
    }
  }

  return (
    <section className="library">
      {items.length > 0 && (
        <div className="library-actions" aria-label="导入漫画">
          <button type="button" onClick={handleImportFolder} disabled={importing}>
            {importing ? "正在导入…" : "导入文件夹"}
          </button>
          <button type="button" onClick={handleImportFile} disabled={importing}>
            {importing ? "正在导入…" : "导入 CBZ/PDF"}
          </button>
        </div>
      )}
      {error !== null && <p role="alert">{error}</p>}
      {items.length === 0 ? (
        <EmptyLibrary
          importing={importing}
          onImportFolder={handleImportFolder}
          onImportFile={handleImportFile}
        />
      ) : (
        <>
          {continueItem !== undefined && filter === "all" && (
            <section className="continue-reading" aria-labelledby="continue-reading-title">
              <div>
                <p className="eyebrow">继续阅读</p>
                <h2 id="continue-reading-title">{continueItem.comic.title}</h2>
                <p>读到第 {Math.min(continueItem.progress!.pageIndex + 1, continueItem.comic.pageCount)} / {continueItem.comic.pageCount} 页</p>
                <button type="button" onClick={() => onOpenComic?.(continueItem.comic)}>
                  继续阅读《{continueItem.comic.title}》
                </button>
              </div>
              <img src={convertFileSrc(continueItem.comic.coverPath)} alt="" />
            </section>
          )}
          <section aria-labelledby="library-list-title">
            <div className="library-section-heading">
              <div>
                <p className="eyebrow">{filter === "recent" ? "最近阅读" : "全部漫画"}</p>
                <h2 id="library-list-title">{filter === "recent" ? "继续你的阅读" : "我的漫画"}</h2>
              </div>
              <span>{visibleItems.length} 部作品</span>
            </div>
            {visibleItems.length === 0 ? (
              <p className="library-empty-filter">还没有阅读记录，打开一部漫画后会显示在这里。</p>
            ) : (
              <ul className="comic-grid">
                {visibleItems.map((item) => (
                  <li key={item.comic.id}>
                    <ComicCard item={item} onOpen={(comic) => onOpenComic?.(comic)} />
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}
    </section>
  );
}
