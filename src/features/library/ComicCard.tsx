import { convertFileSrc } from "@tauri-apps/api/core";
import { BookOpen } from "lucide-react";

import type { Comic, ReadingProgress } from "../../lib/domain";

export interface LibraryCardItem {
  comic: Comic;
  progress?: ReadingProgress;
}

export interface ComicCardProps {
  item: LibraryCardItem;
  onOpen: (comic: Comic) => void;
}

function progressLabel(comic: Comic, progress: ReadingProgress | undefined): string {
  if (progress === undefined) return `共 ${comic.pageCount} 页`;
  return `读到第 ${Math.min(progress.pageIndex + 1, comic.pageCount)} / ${comic.pageCount} 页`;
}

export function ComicCard({ item, onOpen }: ComicCardProps) {
  const { comic, progress } = item;
  const completed = progress === undefined || comic.pageCount === 0
    ? 0
    : Math.min(((progress.pageIndex + 1) / comic.pageCount) * 100, 100);

  return (
    <article className="comic-card">
      <img className="comic-cover" src={convertFileSrc(comic.coverPath)} alt={`${comic.title} 封面`} />
      <div className="comic-card-content">
        <h2>{comic.title}</h2>
        <p>{progressLabel(comic, progress)}</p>
        {progress !== undefined && (
          <div className="comic-progress" aria-label={`${comic.title} 阅读进度 ${Math.round(completed)}%`}>
            <span style={{ width: `${completed}%` }} />
          </div>
        )}
        <button
          type="button"
          aria-label={progress === undefined ? `开始阅读《${comic.title}》` : `从卡片继续阅读《${comic.title}》`}
          onClick={() => onOpen(comic)}
        >
          <BookOpen aria-hidden="true" size={16} />
          {progress === undefined ? "开始阅读" : "继续阅读"}
        </button>
      </div>
    </article>
  );
}
