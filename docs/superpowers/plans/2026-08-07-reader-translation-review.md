# 闃呰鍣ㄧ炕璇戠姸鎬佷笌鏍″鎶藉眽 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 鍦ㄤ笉闃诲鍘熷浘闃呰鐨勫墠鎻愪笅锛屾彁渚涚湡瀹?OCR 鐘舵€併€侀€愭鏍″銆佹湳璇洖鍐欎笌鏈湴淇濆瓨鐨勯槄璇诲櫒缈昏瘧宸ヤ綔鍖恒€?
**Architecture:** Rust 澧炲姞涓€涓皬鍨嬮〉闈㈠垎鏋愭湇鍔★細鍏堟寜椤甸潰鍐呭鍝堝笇璇诲彇 OCR 缂撳瓨锛屾湭鍛戒腑鏃跺湪鍚庡彴绾跨▼璋冪敤宸叉湁 ONNX 绠＄嚎锛屽苟灏嗙己妯″瀷鍜屽け璐ヤ綔涓哄彲搴忓垪鍖栫姸鎬佽繑鍥炪€俁eact 鐨?`features/translation` 閫氳繃鐙珛 store 璇诲彇璇ュ绾︼紱闃呰鍣ㄥ彧璐熻矗缁勫悎 HUD銆佸浘灞傚拰鏍″鎶藉眽锛屼笉鐩存帴璁块棶 Tauri 鎴?SQLite銆?
**Tech Stack:** Tauri 2銆丷ust銆丼QLite/rusqlite銆丱NNX Runtime/ort銆丷eact 19銆乀ypeScript銆乂itest銆乀esting Library銆?
## Global Constraints

- 鍘熷浘闃呰涓嶅緱渚濊禆 OCR銆佹ā鍨嬨€佺炕璇戞湇鍔℃垨鏍″鏁版嵁銆?- 娌℃湁瀹為檯杩斿洖鐨?OCR銆佹ā鍨嬨€佽€楁椂銆乀oken 鎴栬瘧鏂囨椂锛岀晫闈笉寰楁覆鏌撹櫄鏋勫€笺€?- HUD 涓庢牎瀵规娊灞変笉浼€犱换浣曠炕璇戠姸鎬侊紱娴嬭瘯蹇呴』鏂█绌洪棽椤典笉鍑虹幇 GPT銆乀oken 鎴栬€楁椂銆?- 鏈樁娈典笉澧炲姞妯″瀷涓嬭浇鐣岄潰銆丄PI Key 淇濆瓨銆佸湪绾跨炕璇戣姹傘€佹秷瀛楁垨宓屽瓧銆?- 鐢ㄦ埛鏈€缁堣瘧鏂囦笌鏈琛ㄥ潎浠呬繚瀛樺埌鏈湴 SQLite銆?- 鐢ㄦ埛鏄庣‘瑕佹眰锛氫笉鏆傚瓨銆佷笉鎻愪氦 Git銆?
---

## File structure

```text
src-tauri/src/
  database.rs                         # PageCorrection 琛ㄣ€佹煡璇㈠拰 upsert
  engine/mod.rs                       # PageAnalysis 鍘熷浘灏哄
  translation.rs                       # 缂撳瓨璇诲彇涓庡崟椤?OCR 鏈嶅姟
  lib.rs                               # 鍚庡彴 Tauri 鍛戒护灏佽
  tests/translation.rs                 # 鏈嶅姟涓庢寔涔呭寲濂戠害
src/
  lib/domain.ts                        # OCR銆佹牎瀵广€佸垎鏋愮粨鏋?TypeScript 绫诲瀷
  lib/translation-store.ts             # Tauri 璋冪敤杈圭晫
  lib/translation-store.test.ts        # store 鍛戒护鍙傛暟鍥炲綊
  features/translation/
    TranslationHud.tsx                 # 鐘舵€併€佽瑷€閫夋嫨鍜岃瘑鍒搷浣?    TranslationLayer.tsx               # 鎸?OCR 澶氳竟褰㈣鐩栫殑鍙偣鍑诲浘灞?    CorrectionDrawer.tsx               # 鍘熸枃銆佺疆淇″害銆佹渶缁堣瘧鏂囦笌鏈琛?    translation.test.tsx               # 鍚勭粍浠跺彲璁块棶鎬т笌浜や簰娴嬭瘯
  features/reader/PageStrip.tsx        # 甯﹀浘灞傜殑椤甸潰濯掍綋瀹瑰櫒
  features/reader/ReaderChrome.tsx     # 鏄剧ず妯″紡鍜岀炕璇?HUD 鎻掓Ы
  features/reader/ReaderPage.tsx       # 椤甸潰鐘舵€佸崗璋?  features/reader/ReaderPage.test.tsx  # 鐪熷疄鏁版嵁椹卞姩鐨勯槄璇诲櫒鍥炲綊
  app/theme.css                         # 鍥惧眰銆丠UD銆佹娊灞夊搷搴斿紡鏍峰紡
README.md                               # 宸插疄鐜板拰鏈疄鐜拌兘鍔涚殑鍑嗙‘璇存槑
```

### Task 1: 淇濆瓨椤电骇鏍″骞舵毚闇插浘灞傛墍闇€灏哄

**Files:**
- Modify: `src-tauri/src/database.rs`
- Modify: `src-tauri/src/engine/mod.rs`
- Modify: `src-tauri/tests/database.rs`
- Modify: `src-tauri/tests/engine_contract.rs`

**Interfaces:**
- Produces `PageCorrection { comic_id, page_index, box_id, source, target, updated_at }`銆?- Produces `Database::upsert_page_correction`, `Database::list_page_corrections` 鍜?`Database::page_path`銆?- Produces `PageAnalysis { width, height, boxes, reading_order, bubble_regions }`锛屽楂樺崟浣嶄负婧愬浘鐗囧儚绱犮€?
- [ ] **Step 1: 鍐欏嚭鏁版嵁搴撴牎瀵规寔涔呭寲鐨勫け璐ユ祴璇曘€?*

鍦?`src-tauri/tests/database.rs` 澧炲姞浠ヤ笅娴嬭瘯锛涘厛鍐欏叆鍚屼竴 `(comic_id, page_index, box_id)` 涓ゆ锛屽啀楠岃瘉鍙繑鍥炴洿鏂板悗鐨勮褰曪細

```rust
#[test]
fn 椤电骇鏍″鎸夋极鐢婚〉鍜屾枃鏈鏇存柊鑰屼笉浼氳鐩栧叾浠栨() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Database::open(&dir.path().join("library.db")).unwrap();
    let comic = db.upsert_comic(&new_comic("D:/a", "A")).unwrap();
    db.upsert_page_correction(&comic.id, 2, "box-1", "鍘熸枃 A", "璇戞枃 A").unwrap();
    db.upsert_page_correction(&comic.id, 2, "box-2", "鍘熸枃 B", "璇戞枃 B").unwrap();
    db.upsert_page_correction(&comic.id, 2, "box-1", "鍘熸枃 A", "淇璇戞枃").unwrap();

    let rows = db.list_page_corrections(&comic.id, 2).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.iter().find(|row| row.box_id == "box-1").unwrap().target, "淇璇戞枃");
    assert_eq!(rows.iter().find(|row| row.box_id == "box-2").unwrap().target, "璇戞枃 B");
}
```

- [ ] **Step 2: 杩愯璇ユ祴璇曪紝纭澶辫触銆?*

杩愯锛歚cargo test --manifest-path src-tauri/Cargo.toml --test database 椤电骇鏍″鎸夋极鐢婚〉鍜屾枃鏈鏇存柊鑰屼笉浼氳鐩栧叾浠栨`
棰勬湡锛氬け璐ワ紝鎻愮ず `upsert_page_correction`銆乣list_page_corrections` 鎴?`PageCorrection` 灏氫笉瀛樺湪銆?
- [ ] **Step 3: 娣诲姞杩佺Щ銆丏TO 涓庢暟鎹簱鏂规硶銆?*

鍦?`MIGRATIONS` 鏈熬娣诲姞琛ㄥ拰鍞竴閿細

```sql
CREATE TABLE IF NOT EXISTS page_corrections (
  comic_id TEXT NOT NULL REFERENCES comics(id) ON DELETE CASCADE,
  page_index INTEGER NOT NULL,
  box_id TEXT NOT NULL,
  source TEXT NOT NULL,
  target TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (comic_id, page_index, box_id)
);
```

鍦?`database.rs` 瀹氫箟搴忓垪鍖?DTO锛屽苟浠ュ弬鏁板寲 SQL 鍐欏叆銆佹煡璇細

```rust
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

pub fn upsert_page_correction(&self, comic_id: &str, page_index: usize, box_id: &str, source: &str, target: &str) -> Result<(), AppError> {
    self.conn.execute(
        "INSERT INTO page_corrections (comic_id, page_index, box_id, source, target, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (comic_id, page_index, box_id)
         DO UPDATE SET source=?4, target=?5, updated_at=?6",
        params![comic_id, page_index as i64, box_id, source, target, now_iso()],
    ).map_err(|e| AppError(format!("淇濆瓨鏍″澶辫触锛歿e}")))?;
    Ok(())
}
```

瀹炵幇 `list_page_corrections`锛屾寜 `box_id` 鎺掑簭锛屽苟鏂板 `page_path(comic_id, page_index)`锛涢〉涓嶅瓨鍦ㄦ椂杩斿洖 `AppError("鎵句笉鍒版寚瀹氭极鐢婚〉")`銆?
鍦?`PageAnalysis` 涓柊澧?`width: u32`銆乣height: u32`锛屽苟鍦?`Pipeline::analyze_page` 鍔犺浇鍥惧儚鍚庝娇鐢?`img.width()`銆乣img.height()` 濉叆锛涗慨姝?`engine_tasks.rs` 鐨勬祴璇曟瀯閫犲€笺€?
- [ ] **Step 4: 杩愯 Rust 鍗曞厓娴嬭瘯锛岀‘璁ら€氳繃銆?*

杩愯锛歚cargo test --manifest-path src-tauri/Cargo.toml --test database --test engine_contract`
棰勬湡锛氶€氳繃锛屼笖 PageAnalysis JSON 鍖呭惈 `width` 涓?`height`銆?
- [ ] **Step 5: 妫€鏌ュ彉鏇翠笖涓嶆彁浜ゃ€?*

杩愯锛歚git diff --check -- src-tauri/src/database.rs src-tauri/src/engine/mod.rs src-tauri/tests/database.rs src-tauri/tests/engine_contract.rs`
棰勬湡锛氭棤绌虹櫧閿欒锛涗笉鎵ц `git add` 鎴?`git commit`銆?
### Task 2: 瀹炵幇缂撳瓨浼樺厛鐨勫崟椤?OCR 鍛戒护

**Files:**
- Create: `src-tauri/src/translation.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/tests/translation.rs`

**Interfaces:**
- Consumes `Database::page_path`銆乣Database::cache_get`銆乣Database::cache_set`銆乣RtDetrDetector`銆乣AdapterOcr`銆乣HeuristicSegmenter`銆?- Produces `PageAnalysisState::{Idle, Ready { analysis }, NeedsModel { model, message }, Failed { message }}`锛屼互 camelCase 鐨勫甫鏍囩 JSON 杩斿洖鍓嶇銆?- Produces Tauri 鍛戒护 `get_page_analysis`銆乣analyze_page`銆乣list_page_corrections` 涓?`upsert_page_correction`銆?
- [ ] **Step 1: 鍐欏嚭鏈嶅姟澶辫触娴嬭瘯銆?*

鍦?`src-tauri/tests/translation.rs` 寤虹珛涓存椂 DB 鍜屽崟椤靛浘鐗囷紝娴嬭瘯涓変釜纭畾鍒嗘敮锛氱紦瀛樹负绌烘椂涓?`Idle`銆佺紦瀛樺瓨鍦ㄦ椂涓?`Ready`銆佹ā鍨嬬洰褰曚负绌烘椂涓?`NeedsModel`锛?
```rust
#[test]
fn 缂撳瓨缂哄け鏃朵负绌洪棽鑰岀己妯″瀷鏃惰繑鍥炲彲鎭㈠鐘舵€?) {
    let fixture = fixture_with_one_page();
    assert!(matches!(get_page_analysis(&fixture.db, &fixture.comic_id, 0).unwrap(), PageAnalysisState::Idle));

    let result = analyze_page(&fixture.db, &fixture.models_dir, &fixture.comic_id, 0, "ja").unwrap();
    assert!(matches!(result, PageAnalysisState::NeedsModel { model, .. } if model == "detector.onnx"));
}
```

- [ ] **Step 2: 杩愯鏈嶅姟娴嬭瘯锛岀‘璁ゅけ璐ャ€?*

杩愯锛歚cargo test --manifest-path src-tauri/Cargo.toml --test translation 缂撳瓨缂哄け鏃朵负绌洪棽鑰岀己妯″瀷鏃惰繑鍥炲彲鎭㈠鐘舵€乣
棰勬湡锛氬け璐ワ紝鎻愮ず妯″潡鎴栫姸鎬佺被鍨嬩笉瀛樺湪銆?
- [ ] **Step 3: 瀹炵幇绾?Rust 椤甸潰鍒嗘瀽鏈嶅姟銆?*

鍒涘缓 `translation.rs`銆傝鍙栭〉闈㈡椂蹇呴』鍏堣鍙栧師濮嬪瓧鑺傘€佺敤 `engine::tasks::content_hash` 鏌?`task_cache`锛屽苟鐢?`serde_json` 瑙ｇ爜銆傚疄鐜扮殑鍏紑褰㈢姸涓猴細

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PageAnalysisState {
    Idle,
    Ready { analysis: PageAnalysis },
    NeedsModel { model: String, message: String },
    Failed { message: String },
}

pub fn get_page_analysis(db: &Database, comic_id: &str, page_index: usize) -> Result<PageAnalysisState, AppError>;
pub fn analyze_page(db: &Database, models_dir: &Path, comic_id: &str, page_index: usize, language: &str) -> Result<PageAnalysisState, AppError>;
```

`analyze_page` 鐨勭紦瀛樺懡涓繀椤昏繑鍥?`Ready`锛涚紦瀛樻湭鍛戒腑鏃舵瀯閫狅細

```rust
let pipeline = Pipeline {
    detector: RtDetrDetector::load(&models_dir.join("detector.onnx")),
    segmenter: HeuristicSegmenter,
    ocr: AdapterOcr::new(models_dir.to_path_buf()),
};
```

鍏堟妸 `RtDetrDetector::load` 鐨?`NeedModel` 杞负 `NeedsModel`锛涘 `Pipeline::analyze_page` 鐨?`NeedModel` 鍋氬悓鏍疯浆鎹紱鍏朵粬 `EngineError` 杞负 `Failed`銆傚彧鍦ㄦ垚鍔熸椂 `cache_set(hash, "ocr", json)`锛屽け璐ユ椂涓嶅啓缂撳瓨銆?
- [ ] **Step 4: 涓?Tauri 娣诲姞鍚庡彴鍛戒护灏佽銆?*

鎶?`AppState.db` 鏀规垚 `Arc<Mutex<Database>>`锛屽湪 setup 鏃朵娇鐢?`Arc::new(Mutex::new(Database::open(...)?))`锛屽苟鍔犲叆 `models_dir: data_dir.join("models")`銆傚皢 OCR 璋冪敤鏀惧湪 `tauri::async_runtime::spawn_blocking` 涓細

```rust
#[tauri::command]
async fn analyze_page(state: tauri::State<'_, AppState>, comic_id: String, page_index: usize, language: String) -> Result<translation::PageAnalysisState, AppError> {
    let db = state.db.clone();
    let models_dir = state.models_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = db.lock().map_err(|_| AppError("鏁版嵁搴撳繖锛岃閲嶈瘯".into()))?;
        translation::analyze_page(&db, &models_dir, &comic_id, page_index, &language)
    }).await.map_err(|err| AppError(format!("璇嗗埆浠诲姟寮傚父锛歿err}")))?
}
```

`get_page_analysis` 鍙鍙栫紦瀛樸€俙list_page_corrections` 鍜?`upsert_page_correction` 鍙浆鍙?Task 1 鐨勬暟鎹簱鏂规硶銆傚皢鍥涗釜鍛戒护鍔犲叆 `tauri::generate_handler!`銆?
- [ ] **Step 5: 杩愯鏈嶅姟娴嬭瘯骞舵鏌ョ紦瀛樺懡涓€?*

杩愯锛歚cargo test --manifest-path src-tauri/Cargo.toml --test translation`
棰勬湡锛氬叏閮ㄩ€氳繃锛涙祴璇曠‘璁ょ己妯″瀷涓嶅啓缂撳瓨锛岄濉紦瀛樺悗 `get_page_analysis` 杩斿洖 `Ready`銆?
- [ ] **Step 6: 妫€鏌ュ彉鏇翠笖涓嶆彁浜ゃ€?*

杩愯锛歚git diff --check -- src-tauri/src/translation.rs src-tauri/src/lib.rs src-tauri/tests/translation.rs`
棰勬湡锛氭棤绌虹櫧閿欒锛涗笉鏆傚瓨銆佷笉鎻愪氦銆?
### Task 3: 寤虹珛鍓嶇缈昏瘧棰嗗煙绫诲瀷涓?Tauri 璁块棶杈圭晫

**Files:**
- Modify: `src/lib/domain.ts`
- Create: `src/lib/translation-store.ts`
- Create: `src/lib/translation-store.test.ts`

**Interfaces:**
- Consumes Task 2 鐨?camelCase 鍛戒护杩斿洖銆?- Produces `translationStore.getPageAnalysis`銆乣translationStore.analyzePage`銆乣translationStore.listPageCorrections`銆乣translationStore.upsertPageCorrection`銆?- Produces `PageAnalysis`銆乣OcrBox`銆乣PageCorrection`銆乣PageAnalysisState` 涓?`SourceLanguage` 绫诲瀷銆?
- [ ] **Step 1: 鍐?store 澶辫触娴嬭瘯銆?*

妯℃嫙 `@tauri-apps/api/core` 鐨?`invoke`锛屾柇瑷€鍛戒护鍚嶇О銆佸弬鏁板拰娉涘瀷杩斿洖鍊艰竟鐣岋細

```ts
it("passes page identity and selected language to analyze_page", async () => {
  mockInvoke.mockResolvedValue({ status: "needsModel", model: "detector.onnx", message: "闇€瑕佷笅杞? });
  await expect(translationStore.analyzePage("comic-1", 4, "ko")).resolves.toMatchObject({ status: "needsModel" });
  expect(mockInvoke).toHaveBeenCalledWith("analyze_page", { comicId: "comic-1", pageIndex: 4, language: "ko" });
});
```

- [ ] **Step 2: 杩愯璇ユ祴璇曪紝纭澶辫触銆?*

杩愯锛歚pnpm.cmd test -- --run src/lib/translation-store.test.ts`
棰勬湡锛氬け璐ワ紝鎻愮ず妯″潡涓嶅瓨鍦ㄣ€?
- [ ] **Step 3: 瀹炵幇涓嶅彲娉勬紡 Tauri 缁嗚妭鐨?store銆?*

鍦?`domain.ts` 澧炲姞锛?
```ts
export type SourceLanguage = "ja" | "ko" | "en";
export interface OcrBox { id: string; text: string; polygon: [number, number][]; confidence: number; language: SourceLanguage; vertical: boolean; bubbleId?: string; }
export interface PageAnalysis { width: number; height: number; boxes: OcrBox[]; readingOrder: string[]; bubbleRegions: [number, number][][]; }
export interface PageCorrection { comicId: string; pageIndex: number; boxId: string; source: string; target: string; updatedAt: string; }
export type PageAnalysisState = { status: "idle" } | { status: "ready"; analysis: PageAnalysis } | { status: "needsModel"; model: string; message: string } | { status: "failed"; message: string };
```

鍦?`translation-store.ts` 灏嗗洓涓懡浠ゅ皝瑁呮垚 Promise 鏂规硶锛涜皟鐢?`get_page_analysis` 鏃跺弬鏁板璞′负 `{ comicId, pageIndex }`锛屼繚瀛樻牎瀵规椂涓?`{ comicId, pageIndex, boxId, source, target }`銆備笉鍦ㄨ鏂囦欢淇濆瓨 React 鐘舵€佹垨澶勭悊瑙嗚鏂囨銆?
- [ ] **Step 4: 杩愯鍓嶇 store 娴嬭瘯銆?*

杩愯锛歚pnpm.cmd test -- --run src/lib/translation-store.test.ts`
棰勬湡锛氶€氳繃锛屽洓涓柟娉曞潎璋冪敤棰勬湡鍛戒护涓?camelCase 鍙傛暟銆?
### Task 4: 浠ユ暟鎹负鍞竴鏉ユ簮鏋勫缓缈昏瘧 HUD銆佽鐩栧眰鍜屾牎瀵规娊灞?
**Files:**
- Create: `src/features/translation/TranslationHud.tsx`
- Create: `src/features/translation/TranslationLayer.tsx`
- Create: `src/features/translation/CorrectionDrawer.tsx`
- Create: `src/features/translation/translation.test.tsx`

**Interfaces:**
- Consumes Task 3 鐨?`PageAnalysisState`銆乣PageCorrection`銆乣SourceLanguage`銆?- Produces `TranslationHud`銆乣TranslationLayer`銆乣CorrectionDrawer`锛屼笁鑰呭潎涓哄彈鎺х粍浠躲€?- Produces鏄剧ず妯″紡 `"original" | "bilingual" | "translated"`銆?
- [ ] **Step 1: 鍐欑粍浠跺け璐ユ祴璇曘€?*

鍦ㄥ崟涓祴璇曟枃浠惰鐩栦互涓嬭涓猴細

```tsx
it("does not invent translation details for an idle page", () => {
  render(<TranslationHud state={{ status: "idle" }} language="ja" onLanguageChange={() => {}} onAnalyze={() => {}} isAnalyzing={false} />);
  expect(screen.getByRole("button", { name: "璇嗗埆褰撳墠椤? })).toBeVisible();
  expect(screen.queryByText(/GPT|Token|姣/)).not.toBeInTheDocument();
});

it("opens correction from a bilingual OCR box and saves the final translation", async () => {
  const save = vi.fn().mockResolvedValue(undefined);
  render(<CorrectionDrawer open box={box} correction={undefined} glossary={[]} onClose={() => {}} onSave={save} onAddGlossary={() => {}} />);
  await userEvent.type(screen.getByLabelText("鏈€缁堣瘧鏂?), "鍒繃鏉?);
  await userEvent.click(screen.getByRole("button", { name: "淇濆瓨鏍″" }));
  expect(save).toHaveBeenCalledWith({ source: box.text, target: "鍒繃鏉? });
});
```

鍙﹀姞鍥惧眰娴嬭瘯锛屾柇瑷€鍙岃妯″紡鐨勬寜閽?`aria-label="鏍″鏂囨湰锛歿box.text}"` 瀛樺湪銆佺偣鍑昏兘鍥炰紶 box ID锛涜瘧鏂囨ā寮忓彧娓叉煋 target 闈炵┖鐨勬牎瀵归」銆?
- [ ] **Step 2: 杩愯缁勪欢娴嬭瘯锛岀‘璁ゅけ璐ャ€?*

杩愯锛歚pnpm.cmd test -- --run src/features/translation/translation.test.tsx`
棰勬湡锛氬け璐ワ紝鎻愮ず缁勪欢鏂囦欢涓嶅瓨鍦ㄣ€?
- [ ] **Step 3: 瀹炵幇涓変釜鍙楁帶缁勪欢銆?*

`TranslationHud` 浣跨敤 `<details>`锛氭姌鍙犳憳瑕佸彧鏄剧ず `灏氭湭鍒嗘瀽`銆乣璇嗗埆涓璥銆乣鏂囧瓧璇嗗埆瀹屾垚`銆乣闇€瑕佹ā鍨媊 鎴栧け璐ユ枃妗堬紱灞曞紑鍐呭鍖呭惈甯︽爣绛剧殑 `<select aria-label="婧愯瑷€">`锛坖a/ko/en锛夊拰涓绘寜閽€俙needsModel` 蹇呴』鏄剧ず `model` 涓?`message`锛沗ready` 蹇呴』鏄剧ず鈥滅炕璇戞湇鍔″緟閰嶇疆鈥濄€?
`TranslationLayer` 鎺ュ彈 `analysis`銆乣displayMode`銆乣corrections`銆乣selectedBoxId`銆傛瘡涓鍙?polygon 鐨?min/max X/Y锛屾寜 `analysis.width`/`analysis.height` 杞负鐧惧垎姣旓紝杈撳嚭缁濆瀹氫綅 `<button>`銆傚弻璇ā寮忔樉绀?`box.text`锛岃瘧鏂囨ā寮忓彧鏄剧ず鍖归厤 correction 鐨?`target`锛涘師鍥炬ā寮忚繑鍥?`null`銆?
`CorrectionDrawer` 鍦?`open` 涓?false 鏃惰繑鍥?`null`锛屼娇鐢?`role="complementary" aria-label="缈昏瘧鏍″"`銆傛病鏈夐€変腑妗嗘椂鏄剧ず鈥滈€夋嫨涓€涓枃瀛楁浠ュ紑濮嬫牎瀵光€濄€傛湁妗嗘椂鏄剧ず鍘熸枃銆佹牸寮忓寲涓虹櫨鍒嗘瘮鐨勭疆淇″害銆佸彧璇绘満鍣ㄨ瘧鏂囩姸鎬佲€滅炕璇戞湇鍔″緟閰嶇疆鈥濄€乣textarea` 鏈€缁堣瘧鏂囥€佷繚瀛樻寜閽€佸姞鍏ユ湳璇〃鎸夐挳鍜屾湳璇垪琛ㄣ€備繚瀛樺け璐ユ椂淇濈暀 textarea 鍐呭骞剁敤 `role="alert"` 鏄剧ず閿欒銆?
- [ ] **Step 4: 杩愯缁勪欢娴嬭瘯锛岀‘璁ら€氳繃銆?*

杩愯锛歚pnpm.cmd test -- --run src/features/translation/translation.test.tsx`
棰勬湡锛氶€氳繃锛涚┖闂茬姸鎬佹棤鍋囨暟鎹紝鍥惧眰鍜屾娊灞夊潎鑳介敭鐩樿闂€?
### Task 5: 灏嗙炕璇戝伐浣滃尯鎺ュ叆闃呰鍣ㄤ笌椤甸潰鐢诲竷

**Files:**
- Modify: `src/features/reader/PageStrip.tsx`
- Modify: `src/features/reader/ReaderChrome.tsx`
- Modify: `src/features/reader/ReaderPage.tsx`
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `src/features/reader/ReaderChrome.test.tsx`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes Task 3 鐨?`translationStore` 涓?Task 4 鐨勪笁涓粍浠躲€?- Produces鑳藉湪褰撳墠椤靛姞杞姐€佽瘑鍒€侀€夋嫨鏂囧瓧妗嗐€佷繚瀛樻牎瀵广€佸姞鍏ユ湳璇〃涓庡垏鎹㈡樉绀烘ā寮忕殑 `ReaderPage`銆?
- [ ] **Step 1: 鍐欓槄璇诲櫒闆嗘垚澶辫触娴嬭瘯銆?*

鎵╁睍鐜版湁 `routeInvoke`锛氳繑鍥?`get_page_analysis` 鐨?ready OCR 鏁版嵁銆佺┖ corrections銆佺┖ glossary锛屽苟鎺ユ敹 `upsert_page_correction`銆乣upsert_glossary`銆傛柊澧炲畬鏁存祦绋嬶細

```tsx
it("saves a correction and exposes it in translated display mode", async () => {
  await setupWithAnalysis();
  await userEvent.click(screen.getByRole("button", { name: "鍙岃" }));
  await userEvent.click(screen.getByRole("button", { name: "鏍″鏂囨湰锛氥亾銈撱伀銇°伅" }));
  await userEvent.type(screen.getByLabelText("鏈€缁堣瘧鏂?), "浣犲ソ");
  await userEvent.click(screen.getByRole("button", { name: "淇濆瓨鏍″" }));
  expect(mockInvoke).toHaveBeenCalledWith("upsert_page_correction", expect.objectContaining({ target: "浣犲ソ" }));
  await userEvent.click(screen.getByRole("button", { name: "璇戞枃" }));
  expect(screen.getByText("浣犲ソ")).toBeVisible();
});
```

鍐嶅姞缂烘ā鍨嬪洖褰掞細`analyze_page` 杩斿洖 `needsModel` 鍚庯紝HUD 鏄剧ず妯″瀷鍚嶏紝鍘熷浘 `<img>` 浠嶅瓨鍦紝鍙岃/璇戞枃鎸夐挳浠嶄笉鍙敤銆?
- [ ] **Step 2: 杩愯闃呰鍣ㄩ泦鎴愭祴璇曪紝纭澶辫触銆?*

杩愯锛歚pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx src/features/reader/ReaderChrome.test.tsx`
棰勬湡锛氬け璐ワ紝缂哄皯鏄剧ず妯″紡銆丠UD 鎴栨牎瀵瑰厓绱犮€?
- [ ] **Step 3: 涓?PageStrip 鎻愪緵瑕嗙洊灞傚涓汇€?*

灏?`PageImage` 鍖呰繘 `page-media` 鐩稿瀹氫綅瀹瑰櫒锛涘悜 `PageStripProps` 澧炲姞锛?
```ts
renderOverlay?: (pageIndex: number) => ReactNode;
```

鍦ㄧ炕椤垫ā寮忚褰撳墠椤靛浘鐗囧拰 `renderOverlay?.(pageIndex)` 澶勪簬鍚屼竴涓?`.page-media`锛涜繛缁ā寮忎粎鍦ㄥ彲瑙侀〉闈㈠疄闄呮覆鏌撳浘鐗囨椂娓叉煋瀵瑰簲鍥惧眰銆備繚鎸佸浘鍍忛敊璇€佹噿鍔犺浇涓庣缉鏀捐涔変笉鍙樸€?
- [ ] **Step 4: 鎺ュ叆 Chrome銆佺姸鎬佸姞杞戒笌鎶藉眽銆?*

鍦?`ReaderView` 鎸佹湁锛?
```ts
const [analysisState, setAnalysisState] = useState<PageAnalysisState>({ status: "idle" });
const [corrections, setCorrections] = useState<PageCorrection[]>([]);
const [sourceLanguage, setSourceLanguage] = useState<SourceLanguage>("ja");
const [displayMode, setDisplayMode] = useState<TranslationDisplayMode>("original");
const [selectedBoxId, setSelectedBoxId] = useState<string | null>(null);
const [drawerOpen, setDrawerOpen] = useState(false);
```

褰?`comic.id` 鎴?`pageIndex` 鏀瑰彉鏃讹紝骞惰璇诲彇 `getPageAnalysis`銆乣listPageCorrections`銆乣libraryStore.listGlossary`锛涘湪 effect cleanup 涓拷鐣ヨ繃鏈熷搷搴斻€傚垏椤垫椂閲嶇疆閫変腑妗嗕笌鎶藉眽銆俙handleAnalyze` 鍏堣缃湰鍦扳€滆瘑鍒腑鈥濓紝璋冪敤 `analyzePage` 鍚庝互杩斿洖缁撴灉鍒锋柊鐘舵€侊紱缁撴灉 ready 鏃跺啀娆¤鍙栨牎瀵广€俙handleSave` 璋冪敤 store 鍚庣敤杩斿洖杈撳叆鏇存柊鏈湴 correction 鏁扮粍锛屽啀鍏佽鈥滆瘧鏂団€濇ā寮忋€傚姞鍏ユ湳璇〃璋冪敤宸叉湁 `libraryStore.upsertGlossaryEntry`锛屾垚鍔熷悗鍒锋柊 glossary銆?
`ReaderChrome` 鎺ュ彈鏄剧ず妯″紡鍙婂彲鐢ㄦ€э紝骞舵覆鏌撳師鍥?鍙岃/璇戞枃鍒嗘鎺т欢涓?`TranslationHud`銆傛湭鏈?analysis 鏃剁鐢ㄥ弻璇紱鏈湁闈炵┖ correction 鏃剁鐢ㄨ瘧鏂囥€傚皢 `TranslationLayer` 閫氳繃 `renderOverlay` 浼犲叆 `PageStrip`锛屽苟灏嗙偣鍑绘杩炴帴鍒?`selectedBoxId` 鍜?`drawerOpen`銆?
- [ ] **Step 5: 娣诲姞涓嶉伄鎸＄敾甯冪殑鏍峰紡銆?*

鍦?`theme.css` 娣诲姞锛歚.page-media { position: relative; display: inline-flex; max-width: 100%; max-height: 100%; }`銆乣.translation-layer`銆乣.translation-box`銆乣.translation-box.is-selected`銆乣.translation-drawer` 鍙婄獎灞忓獟浣撴煡璇€傚浘灞傛寜閽簲浣跨敤鍗婇€忔槑 surface/杈规锛岀劍鐐圭幆娌跨敤 `--focus-ring`锛涙娊灞?`position: absolute; right: 16px; top: 80px; bottom: 64px; z-index: 5`锛屽湪 800px 浠ヤ笅鏀逛负宸﹀彸 8px銆佸簳閮?8px 鐨勮鐩栭潰鏉裤€備笉寰楃粰 `.page-strip` 娣诲姞妯悜婧㈠嚭銆?
- [ ] **Step 6: 杩愯闃呰鍣ㄦ祴璇曪紝纭閫氳繃銆?*

杩愯锛歚pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx src/features/reader/ReaderChrome.test.tsx`
棰勬湡锛氶€氳繃鏃㈡湁閿洏銆佺缉鏀俱€佺缉鐣ュ浘娴嬭瘯鍜屾柊澧炴牎瀵?缂烘ā鍨嬫祴璇曘€?
### Task 6: 瀹屾暣楠岃瘉涓庡噯纭枃妗?
**Files:**
- Modify: `README.md`

**Interfaces:**
- Consumes鎵€鏈夊畬鎴愮殑鐢ㄦ埛娴佺▼銆?- Produces鍑嗙‘鐨勫姛鑳借竟鐣屻€佸鐜板懡浠ゅ拰鍙獙璇佷氦浠樸€?
- [ ] **Step 1: 鏇存柊 README 鐨勮兘鍔涜竟鐣屻€?*

鍦?README 鍔熻兘鍒楄〃涓姞鍏モ€滄湰鍦?OCR 鐘舵€併€佺己妯″瀷鎻愮ず銆侀€愭鎵嬪伐鏍″銆佹湳璇〃鏈湴淇濆瓨鈥濓紱鏄庣‘鍐欐槑鈥滄ā鍨嬩笅杞界晫闈€丄PI 閰嶇疆鍜屽湪绾胯嚜鍔ㄧ炕璇戝皻鏈湪褰撳墠 UI 涓彁渚涒€濄€備繚鐣欏鍏ャ€侀槄璇绘ā寮忓拰鏈湴瀛樺偍璇存槑銆?
- [ ] **Step 2: 杩愯鍓嶇瀹屾暣楠岃瘉銆?*

杩愯锛歚pnpm.cmd test -- --run`
棰勬湡锛氬叏閮ㄥ墠绔祴璇曢€氳繃銆?
- [ ] **Step 3: 鏋勫缓鍓嶇浜х墿銆?*

杩愯锛歚pnpm.cmd build`
棰勬湡锛歚tsc` 涓?Vite 鎴愬姛锛岀敓鎴?`dist/`銆?
- [ ] **Step 4: 杩愯 Rust 瀹屾暣楠岃瘉銆?*

杩愯锛歚cargo test --manifest-path src-tauri/Cargo.toml`
棰勬湡锛氭暟鎹簱銆佸紩鎿庡绾︺€佷换鍔°€佷笅杞戒笌鏂板缈昏瘧鏈嶅姟娴嬭瘯閫氳繃锛涚湡瀹炴ā鍨嬮泦鎴愭祴璇曞湪妯″瀷鏈畨瑁呮椂鎸夌幇鏈夌害瀹氳烦杩囥€?
- [ ] **Step 5: 鍋氭渶缁堝樊寮傛鏌ヤ笖涓嶆彁浜ゃ€?*

杩愯锛歚git diff --check`
棰勬湡锛氭湰闃舵淇敼鏃犵┖鐧介敊璇紱淇濈暀鐢ㄦ埛宸叉湁鐨勬棤鍏冲伐浣滃尯鍙樻洿锛屼笖涓嶆墽琛屾殏瀛樻垨鎻愪氦銆?
