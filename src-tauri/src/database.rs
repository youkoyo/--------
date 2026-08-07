//! SQLite 数据层：五表迁移（comics / pages / reading_progress / task_cache /
//! glossary_entries）与书库仓储。错误一律为中文 AppError。

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::import::AppError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comic {
    pub id: String,
    pub title: String,
    pub source_path: String,
    pub source_kind: String,
    pub page_count: usize,
    pub cover_path: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct NewComic {
    pub title: String,
    pub source_path: String,
    pub source_kind: String,
    pub page_count: usize,
    pub cover_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub comic_id: String,
    pub page_index: usize,
    pub scroll_ratio: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    pub id: String,
    pub comic_id: String,
    pub source: String,
    pub target: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCorrection {
    pub comic_id: String,
    pub page_index: usize,
    pub box_id: String,
    pub source: String,
    pub target: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApiProtocol {
    ChatCompletions,
    Responses,
}

impl ApiProtocol {
    fn as_db(self) -> &'static str {
        match self {
            Self::ChatCompletions => "chatCompletions",
            Self::Responses => "responses",
        }
    }

    fn from_db(value: &str) -> Result<Self, AppError> {
        match value {
            "chatCompletions" => Ok(Self::ChatCompletions),
            "responses" => Ok(Self::Responses),
            _ => Err(AppError("翻译设置协议无效".into())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationSettings {
    pub base_url: String,
    pub model: String,
    pub protocol: ApiProtocol,
    pub auto_translate: bool,
}

#[derive(Debug, Clone)]
pub struct NewPageTranslation {
    pub comic_id: String,
    pub page_index: usize,
    pub box_id: String,
    pub ocr_source: String,
    pub target: String,
    pub source_language: String,
    pub target_language: String,
    pub provider_model: String,
    pub latency_ms: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageTranslation {
    pub comic_id: String,
    pub page_index: usize,
    pub box_id: String,
    pub ocr_source: String,
    pub target: String,
    pub source_language: String,
    pub target_language: String,
    pub provider_model: String,
    pub latency_ms: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub updated_at: String,
}

pub struct Database {
    conn: Connection,
}

fn now_iso() -> String {
    // 简化实现：RFC3339 秒级精度，足够"最近阅读"排序与展示
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{secs}")
}

fn new_id() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
    );
    format!("{:016x}{:016x}", h.finish(), h.finish().rotate_left(32))
}

const MIGRATIONS: &str = "
CREATE TABLE IF NOT EXISTS comics (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  source_path TEXT NOT NULL UNIQUE,
  source_kind TEXT NOT NULL,
  page_count INTEGER NOT NULL,
  cover_path TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS pages (
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL,
  path TEXT NOT NULL,
  PRIMARY KEY (comic_id, page_index)
);
CREATE TABLE IF NOT EXISTS reading_progress (
  comic_id TEXT PRIMARY KEY REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL,
  scroll_ratio REAL NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS task_cache (
  content_hash TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  payload TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS glossary_entries (
  id TEXT PRIMARY KEY,
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  source TEXT NOT NULL,
  target TEXT NOT NULL,
  created_at TEXT NOT NULL,
  UNIQUE (comic_id, source)
);
CREATE TABLE IF NOT EXISTS page_corrections (
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL,
  box_id TEXT NOT NULL,
  source TEXT NOT NULL,
  target TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (comic_id, page_index, box_id)
);
CREATE TABLE IF NOT EXISTS translation_settings (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  base_url TEXT NOT NULL,
  model TEXT NOT NULL,
  protocol TEXT NOT NULL,
  auto_translate INTEGER NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS page_translations (
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL,
  box_id TEXT NOT NULL,
  ocr_source TEXT NOT NULL,
  target TEXT NOT NULL,
  source_language TEXT NOT NULL,
  target_language TEXT NOT NULL,
  provider_model TEXT NOT NULL,
  latency_ms INTEGER NOT NULL,
  input_tokens INTEGER,
  output_tokens INTEGER,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (comic_id, page_index, box_id, source_language, target_language)
);
";

impl Database {
    /// 打开（必要时创建）数据库并执行迁移。
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(AppError::from)?;
        }
        let conn = Connection::open(path).map_err(|e| AppError(format!("无法打开数据库：{e}")))?;
        conn.execute_batch(MIGRATIONS)
            .map_err(|e| AppError(format!("数据库迁移失败：{e}")))?;
        Ok(Database { conn })
    }

    /// 按 source_path 去重：已存在则更新并保留原 id。
    pub fn upsert_comic(&mut self, input: &NewComic) -> Result<Comic, AppError> {
        let existing: Option<(String,)> = self
            .conn
            .query_row(
                "SELECT id FROM comics WHERE source_path = ?1",
                params![input.source_path],
                |row| Ok((row.get::<_, String>(0)?,)),
            )
            .optional()
            .map_err(|e| AppError(format!("查询作品失败：{e}")))?;
        let now = now_iso();
        let id = match existing {
            Some((id,)) => {
                self.conn
                    .execute(
                        "UPDATE comics SET title=?2, source_kind=?3, page_count=?4, cover_path=?5, updated_at=?6 WHERE id=?1",
                        params![id, input.title, input.source_kind, input.page_count as i64, input.cover_path, now],
                    )
                    .map_err(|e| AppError(format!("更新作品失败：{e}")))?;
                id
            }
            None => {
                let id = new_id();
                self.conn
                    .execute(
                        "INSERT INTO comics (id, title, source_path, source_kind, page_count, cover_path, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                        params![id, input.title, input.source_path, input.source_kind, input.page_count as i64, input.cover_path, now],
                    )
                    .map_err(|e| AppError(format!("写入作品失败：{e}")))?;
                id
            }
        };
        Ok(Comic {
            id,
            title: input.title.clone(),
            source_path: input.source_path.clone(),
            source_kind: input.source_kind.clone(),
            page_count: input.page_count,
            cover_path: input.cover_path.clone(),
            updated_at: now,
        })
    }

    pub fn list_comics(&self) -> Result<Vec<Comic>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, source_path, source_kind, page_count, cover_path, updated_at FROM comics ORDER BY updated_at DESC")
            .map_err(|e| AppError(format!("查询作品失败：{e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Comic {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    source_path: row.get(2)?,
                    source_kind: row.get(3)?,
                    page_count: row.get::<_, i64>(4)? as usize,
                    cover_path: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(|e| AppError(format!("查询作品失败：{e}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError(format!("查询作品失败：{e}")))
    }

    /// 事务内原子完成"upsert 作品 + 替换页列表"：任一步失败不写半条记录。
    pub fn import_comic(&mut self, input: &NewComic, pages: &[String]) -> Result<Comic, AppError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| AppError(format!("写入作品失败：{e}")))?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM comics WHERE source_path = ?1",
                params![input.source_path],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| AppError(format!("查询作品失败：{e}")))?;
        let now = now_iso();
        let id = match existing {
            Some(id) => {
                tx.execute(
                    "UPDATE comics SET title=?2, source_kind=?3, page_count=?4, cover_path=?5, updated_at=?6 WHERE id=?1",
                    params![id, input.title, input.source_kind, input.page_count as i64, input.cover_path, now],
                )
                .map_err(|e| AppError(format!("更新作品失败：{e}")))?;
                id
            }
            None => {
                let id = new_id();
                tx.execute(
                    "INSERT INTO comics (id, title, source_path, source_kind, page_count, cover_path, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                    params![id, input.title, input.source_path, input.source_kind, input.page_count as i64, input.cover_path, now],
                )
                .map_err(|e| AppError(format!("写入作品失败：{e}")))?;
                id
            }
        };
        tx.execute("DELETE FROM pages WHERE comic_id = ?1", params![id])
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))?;
        for (index, path) in pages.iter().enumerate() {
            tx.execute(
                "INSERT INTO pages (comic_id, page_index, path) VALUES (?1, ?2, ?3)",
                params![id, index as i64, path],
            )
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))?;
        }
        tx.commit()
            .map_err(|e| AppError(format!("写入作品失败：{e}")))?;
        Ok(Comic {
            id,
            title: input.title.clone(),
            source_path: input.source_path.clone(),
            source_kind: input.source_kind.clone(),
            page_count: input.page_count,
            cover_path: input.cover_path.clone(),
            updated_at: now,
        })
    }

    /// 事务内原子替换页列表。
    pub fn replace_pages(&mut self, comic_id: &str, pages: &[String]) -> Result<(), AppError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))?;
        tx.execute("DELETE FROM pages WHERE comic_id = ?1", params![comic_id])
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))?;
        for (index, path) in pages.iter().enumerate() {
            tx.execute(
                "INSERT INTO pages (comic_id, page_index, path) VALUES (?1, ?2, ?3)",
                params![comic_id, index as i64, path],
            )
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))?;
        }
        tx.commit()
            .map_err(|e| AppError(format!("写入页列表失败：{e}")))
    }

    pub fn list_pages(&self, comic_id: &str) -> Result<Vec<String>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path FROM pages WHERE comic_id = ?1 ORDER BY page_index")
            .map_err(|e| AppError(format!("查询页列表失败：{e}")))?;
        let rows = stmt
            .query_map(params![comic_id], |row| row.get::<_, String>(0))
            .map_err(|e| AppError(format!("查询页列表失败：{e}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError(format!("查询页列表失败：{e}")))
    }

    pub fn page_path(&self, comic_id: &str, page_index: usize) -> Result<String, AppError> {
        self.conn
            .query_row(
                "SELECT path FROM pages WHERE comic_id = ?1 AND page_index = ?2",
                params![comic_id, page_index as i64],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| AppError(format!("查询漫画页失败：{e}")))?
            .ok_or_else(|| AppError("找不到指定漫画页".into()))
    }

    pub fn save_progress(
        &self,
        comic_id: &str,
        page_index: usize,
        scroll_ratio: f64,
    ) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO reading_progress (comic_id, page_index, scroll_ratio, updated_at) VALUES (?1,?2,?3,?4)
                 ON CONFLICT (comic_id) DO UPDATE SET page_index=?2, scroll_ratio=?3, updated_at=?4",
                params![comic_id, page_index as i64, scroll_ratio, now_iso()],
            )
            .map_err(|e| AppError(format!("保存阅读进度失败：{e}")))?;
        Ok(())
    }

    pub fn get_progress(&self, comic_id: &str) -> Result<Option<Progress>, AppError> {
        self.conn
            .query_row(
                "SELECT comic_id, page_index, scroll_ratio, updated_at FROM reading_progress WHERE comic_id = ?1",
                params![comic_id],
                |row| {
                    Ok(Progress {
                        comic_id: row.get(0)?,
                        page_index: row.get::<_, i64>(1)? as usize,
                        scroll_ratio: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(|e| AppError(format!("查询阅读进度失败：{e}")))
    }

    /// 术语表按 (comic_id, source) 去重：已存在则更新 target，保留原 id 与 created_at。
    pub fn upsert_glossary(
        &mut self,
        comic_id: &str,
        source: &str,
        target: &str,
    ) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO glossary_entries (id, comic_id, source, target, created_at) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT (comic_id, source) DO UPDATE SET target=?4",
                params![new_id(), comic_id, source, target, now_iso()],
            )
            .map_err(|e| AppError(format!("写入术语失败：{e}")))?;
        Ok(())
    }

    pub fn list_glossary(&self, comic_id: &str) -> Result<Vec<GlossaryEntry>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, comic_id, source, target, created_at FROM glossary_entries WHERE comic_id = ?1 ORDER BY created_at")
            .map_err(|e| AppError(format!("查询术语失败：{e}")))?;
        let rows = stmt
            .query_map(params![comic_id], |row| {
                Ok(GlossaryEntry {
                    id: row.get(0)?,
                    comic_id: row.get(1)?,
                    source: row.get(2)?,
                    target: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| AppError(format!("查询术语失败：{e}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError(format!("查询术语失败：{e}")))
    }

    pub fn upsert_page_correction(
        &self,
        comic_id: &str,
        page_index: usize,
        box_id: &str,
        source: &str,
        target: &str,
    ) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO page_corrections (comic_id, page_index, box_id, source, target, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (comic_id, page_index, box_id)
                 DO UPDATE SET source=?4, target=?5, updated_at=?6",
                params![comic_id, page_index as i64, box_id, source, target, now_iso()],
            )
            .map_err(|e| AppError(format!("保存校对失败：{e}")))?;
        Ok(())
    }

    pub fn list_page_corrections(
        &self,
        comic_id: &str,
        page_index: usize,
    ) -> Result<Vec<PageCorrection>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT comic_id, page_index, box_id, source, target, updated_at
                 FROM page_corrections
                 WHERE comic_id = ?1 AND page_index = ?2
                 ORDER BY box_id",
            )
            .map_err(|e| AppError(format!("查询校对失败：{e}")))?;
        let rows = stmt
            .query_map(params![comic_id, page_index as i64], |row| {
                Ok(PageCorrection {
                    comic_id: row.get(0)?,
                    page_index: row.get::<_, i64>(1)? as usize,
                    box_id: row.get(2)?,
                    source: row.get(3)?,
                    target: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| AppError(format!("查询校对失败：{e}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError(format!("查询校对失败：{e}")))
    }

    pub fn get_translation_settings(&self) -> Result<Option<TranslationSettings>, AppError> {
        self.conn
            .query_row(
                "SELECT base_url, model, protocol, auto_translate FROM translation_settings WHERE singleton = 1",
                [],
                |row| {
                    let protocol: String = row.get(2)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        protocol,
                        row.get::<_, i64>(3)? != 0,
                    ))
                },
            )
            .optional()
            .map_err(|e| AppError(format!("查询翻译设置失败：{e}")))?
            .map(|(base_url, model, protocol, auto_translate)| {
                Ok(TranslationSettings {
                    base_url,
                    model,
                    protocol: ApiProtocol::from_db(&protocol)?,
                    auto_translate,
                })
            })
            .transpose()
    }

    pub fn save_translation_settings(
        &self,
        settings: &TranslationSettings,
    ) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO translation_settings (singleton, base_url, model, protocol, auto_translate, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (singleton) DO UPDATE SET
                   base_url=?1, model=?2, protocol=?3, auto_translate=?4, updated_at=?5",
                params![
                    settings.base_url,
                    settings.model,
                    settings.protocol.as_db(),
                    settings.auto_translate as i64,
                    now_iso(),
                ],
            )
            .map_err(|e| AppError(format!("保存翻译设置失败：{e}")))?;
        Ok(())
    }

    pub fn upsert_page_translations(
        &mut self,
        translations: &[NewPageTranslation],
    ) -> Result<(), AppError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| AppError(format!("保存机器译文失败：{e}")))?;
        for translation in translations {
            tx.execute(
                "INSERT INTO page_translations
                  (comic_id, page_index, box_id, ocr_source, target, source_language, target_language,
                   provider_model, latency_ms, input_tokens, output_tokens, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT (comic_id, page_index, box_id, source_language, target_language) DO UPDATE SET
                   ocr_source=?4, target=?5, provider_model=?8, latency_ms=?9,
                   input_tokens=?10, output_tokens=?11, updated_at=?12",
                params![
                    translation.comic_id,
                    translation.page_index as i64,
                    translation.box_id,
                    translation.ocr_source,
                    translation.target,
                    translation.source_language,
                    translation.target_language,
                    translation.provider_model,
                    translation.latency_ms as i64,
                    translation.input_tokens.map(|value| value as i64),
                    translation.output_tokens.map(|value| value as i64),
                    now_iso(),
                ],
            )
            .map_err(|e| AppError(format!("保存机器译文失败：{e}")))?;
        }
        tx.commit()
            .map_err(|e| AppError(format!("保存机器译文失败：{e}")))
    }

    pub fn list_page_translations(
        &self,
        comic_id: &str,
        page_index: usize,
    ) -> Result<Vec<PageTranslation>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT comic_id, page_index, box_id, ocr_source, target, source_language, target_language,
                        provider_model, latency_ms, input_tokens, output_tokens, updated_at
                 FROM page_translations WHERE comic_id=?1 AND page_index=?2 ORDER BY box_id",
            )
            .map_err(|e| AppError(format!("查询机器译文失败：{e}")))?;
        let rows = stmt
            .query_map(params![comic_id, page_index as i64], |row| {
                Ok(PageTranslation {
                    comic_id: row.get(0)?,
                    page_index: row.get::<_, i64>(1)? as usize,
                    box_id: row.get(2)?,
                    ocr_source: row.get(3)?,
                    target: row.get(4)?,
                    source_language: row.get(5)?,
                    target_language: row.get(6)?,
                    provider_model: row.get(7)?,
                    latency_ms: row.get::<_, i64>(8)? as u64,
                    input_tokens: row.get::<_, Option<i64>>(9)?.map(|value| value as u64),
                    output_tokens: row.get::<_, Option<i64>>(10)?.map(|value| value as u64),
                    updated_at: row.get(11)?,
                })
            })
            .map_err(|e| AppError(format!("查询机器译文失败：{e}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError(format!("查询机器译文失败：{e}")))
    }

    /// OCR/翻译等内容缓存（键为内容哈希）。
    pub fn cache_set(&self, hash: &str, kind: &str, payload: &str) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO task_cache (content_hash, kind, payload, updated_at) VALUES (?1,?2,?3,?4)
                 ON CONFLICT (content_hash) DO UPDATE SET kind=?2, payload=?3, updated_at=?4",
                params![hash, kind, payload, now_iso()],
            )
            .map_err(|e| AppError(format!("写入缓存失败：{e}")))?;
        Ok(())
    }

    pub fn cache_get(&self, hash: &str) -> Result<Option<String>, AppError> {
        self.conn
            .query_row(
                "SELECT payload FROM task_cache WHERE content_hash = ?1",
                params![hash],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| AppError(format!("查询缓存失败：{e}")))
    }
}
