import { invoke } from "@tauri-apps/api/core";

import type { Comic, GlossaryEntry, ReadingProgress } from "./domain";

export interface SaveProgressInput {
  comicId: string;
  pageIndex: number;
  scrollRatio: number;
}

export type NewGlossaryEntry = Omit<GlossaryEntry, "id" | "createdAt">;

export interface ImportResult {
  comic: Comic;
  pages: string[];
}

/** 书库数据访问：全部经由 Tauri 命令落到 SQLite（测试时 mock invoke）。 */
export const libraryStore = {
  importSource(path: string): Promise<ImportResult> {
    return invoke<ImportResult>("import_source", { path });
  },

  listComics(): Promise<Comic[]> {
    return invoke<Comic[]>("list_comics");
  },

  listPages(comicId: string): Promise<string[]> {
    return invoke<string[]>("list_pages", { comicId });
  },

  saveProgress(input: SaveProgressInput): Promise<void> {
    return invoke<void>("save_progress", {
      comicId: input.comicId,
      pageIndex: input.pageIndex,
      scrollRatio: input.scrollRatio,
    });
  },

  async getProgress(comicId: string): Promise<ReadingProgress | undefined> {
    const progress = await invoke<ReadingProgress | null>("get_progress", {
      comicId,
    });
    return progress ?? undefined;
  },

  upsertGlossaryEntry(input: NewGlossaryEntry): Promise<void> {
    return invoke<void>("upsert_glossary", {
      comicId: input.comicId,
      source: input.source,
      target: input.target,
    });
  },

  listGlossary(comicId: string): Promise<GlossaryEntry[]> {
    return invoke<GlossaryEntry[]>("list_glossary", { comicId });
  },
};
