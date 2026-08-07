# Reader-First Foundation, Library, and Reader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the template-like interface with a cohesive desktop design system, an editorial-style manga library, and an immersive reader chrome without changing OCR, translation, or database contracts.

**Architecture:** Keep React state local to each feature and retain the existing Tauri `libraryStore` boundary. Introduce a small internal UI primitive layer and an application shell, then compose them in the library and reader features. The reader remains fully usable without OCR or translation; its HUD displays only reading state in this phase.

**Tech Stack:** React 19, TypeScript, Vite, Vitest, Testing Library, CSS custom properties, Tauri 2, `lucide-react` for accessible SVG icons.

## Global Constraints

- Target Windows desktop first; support a compact 800px-wide window without horizontal viewport scrolling.
- Do not change Rust commands, SQLite schema, OCR behavior, translation behavior, or model-download behavior in this plan.
- Do not expose unavailable translation, OCR, favorites, search, or settings actions as enabled controls.
- Preserve existing image-folder, CBZ/ZIP, PDF import; paged/continuous reading; zoom; fullscreen; and progress persistence behavior.
- Use the existing `paper`, `night`, and `system` theme preferences; default remains `system`.
- Use `lucide-react`; do not add another component library, CSS framework, or icon package.
- All interactive controls must have a visible keyboard focus treatment and an accessible name.
- Do not create Git commits; the user explicitly requested no commits.
- Treat the existing failing keyboard-navigation test as a baseline blocker: diagnose it under the debugging workflow before changing product code. Do not weaken the assertion merely to get a green suite.

---

## Planned File Structure

```text
src/
  app/
    AppShell.tsx                 desktop frame and view-specific slots
    AppShell.test.tsx
    navigation.ts                navigation and API-state presentation types
    theme.css                    reset, semantic tokens, component and layout styles
    ThemeSwitch.tsx              shared theme selector, no App dependency
  components/ui/
    IconButton.tsx               labelled compact icon control
    SegmentedControl.tsx         keyboard-friendly exclusive mode selector
    StatusPill.tsx               neutral/success/warning/error status badge
    ui.test.tsx
  features/library/
    EmptyLibrary.tsx             import-oriented first-run state
    ComicCard.tsx                progress-aware responsive cover card
    LibraryPage.tsx              list loading, import flow, library composition
    LibraryPage.test.tsx
  features/reader/
    ReaderChrome.tsx             reader top bar, collapsible thumbnail rail, HUD
    ReaderChrome.test.tsx
    ReaderPage.tsx               data loading and ReaderChrome/PageStrip composition
    ReaderPage.test.tsx
    ReaderToolbar.tsx            removed after its contents migrate to ReaderChrome
  App.tsx                        selects library or reader and passes AppShell slots
  App.test.tsx
```

`LibraryPage` derives an optional progress value with existing `getProgress(comicId)` calls. It must not add an N+1 Rust endpoint in this phase; a batched library summary command belongs to a later performance-focused backend plan.

## Task 1: Establish a Verified UI Baseline and Icon Dependency

**Files:**
- Modify: `package.json`
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `src/features/reader/ReaderPage.tsx` only if root-cause investigation proves a production defect

**Interfaces:**
- Consumes: existing `ReaderPage`, `readerReducer`, and Tauri mocks.
- Produces: a reproducible passing baseline before any UI refactor.

- [ ] **Step 1: Reproduce the existing keyboard-navigation failure in isolation.**

Run:

```powershell
pnpm.cmd test -- --run src/features/reader/ReaderPage.test.tsx
```

Expected: record whether `ArrowRight` still leaves the image at `page-1` and preserve the full failure output in the work log.

- [ ] **Step 2: Inspect the complete event path before editing.**

Verify these facts in `ReaderPage.tsx`:

```ts
window.addEventListener("keydown", onKeyDown);
dispatch({ type: "goToPage", pageIndex: state.pageIndex + 1 });
<PageStrip pageIndex={state.pageIndex} />
```

Then add one temporary test assertion at the component boundary—not a production `console.log`—that proves the listener is registered before the event is dispatched. Remove that temporary assertion after the cause is known.

- [ ] **Step 3: Make the smallest root-cause fix and retain the behavioral assertion.**

If the listener is missing when the event fires, wait for an observable registration condition in the test rather than changing the expected `page-2` result. If the listener runs but state does not change, fix the event/state path in production and add a regression test. The final test must keep this assertion:

```ts
fireEvent.keyDown(window, { key: "ArrowRight" });
await waitFor(() => {
  expect(container.querySelector("img")).toHaveAttribute(
    "src",
    expect.stringContaining("page-2"),
  );
});
```

- [ ] **Step 4: Add the icon dependency.**

Run:

```powershell
pnpm.cmd add lucide-react
```

Expected: `package.json` and `pnpm-lock.yaml` contain `lucide-react`; no other dependency is added.

- [ ] **Step 5: Verify the baseline.**

Run:

```powershell
pnpm.cmd test -- --run
pnpm.cmd build
```

Expected: all tests pass and TypeScript/Vite complete without errors.

## Task 2: Build the Theme Tokens and Reusable UI Primitives

**Files:**
- Create: `src/app/ThemeSwitch.tsx`
- Create: `src/components/ui/IconButton.tsx`
- Create: `src/components/ui/SegmentedControl.tsx`
- Create: `src/components/ui/StatusPill.tsx`
- Create: `src/components/ui/ui.test.tsx`
- Modify: `src/app/theme.css`
- Modify: `src/App.tsx`

**Interfaces:**
- Consumes: `useTheme`, `ThemeName`, `lucide-react` icon components.
- Produces:

```ts
export type StatusTone = "neutral" | "success" | "warning" | "error";
export function StatusPill(props: {
  tone: StatusTone; label: string; detail?: string; onClick?: () => void;
}): JSX.Element;

export function IconButton(props: {
  label: string; icon: LucideIcon; onClick: () => void; pressed?: boolean; disabled?: boolean;
}): JSX.Element;

export function SegmentedControl<T extends string>(props: {
  label: string; value: T; options: readonly { value: T; label: string; disabled?: boolean }[];
  onChange: (value: T) => void;
}): JSX.Element;
```

- [ ] **Step 1: Write the failing primitive tests.**

In `src/components/ui/ui.test.tsx`, cover an accessible icon button, a clickable status pill, and an exclusive segment choice:

```tsx
it("uses the supplied label for an icon-only button", () => {
  render(<IconButton label="打开目录" icon={Menu} onClick={vi.fn()} />);
  expect(screen.getByRole("button", { name: "打开目录" })).toBeVisible();
});

it("marks only the selected segment as pressed", () => {
  render(<SegmentedControl label="显示模式" value="original" options={modes} onChange={vi.fn()} />);
  expect(screen.getByRole("button", { name: "原文" })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByRole("button", { name: "双语" })).toHaveAttribute("aria-pressed", "false");
});
```

- [ ] **Step 2: Run the primitive test to verify it fails.**

Run:

```powershell
pnpm.cmd test -- --run src/components/ui/ui.test.tsx
```

Expected: FAIL because the primitive modules do not exist.

- [ ] **Step 3: Implement the primitives with semantic native controls.**

Use this implementation shape; icon-only controls must not use a bare SVG as their accessible name:

```tsx
export function IconButton({ label, icon: Icon, onClick, pressed, disabled }: IconButtonProps) {
  return <button className="ui-icon-button" type="button" aria-label={label}
    aria-pressed={pressed} disabled={disabled} onClick={onClick}>
    <Icon aria-hidden="true" size={18} strokeWidth={1.8} />
  </button>;
}

export function StatusPill({ tone, label, detail, onClick }: StatusPillProps) {
  const content = <><span className="ui-status-dot" aria-hidden="true" />{label}{detail && <span>{detail}</span>}</>;
  return onClick
    ? <button className={`ui-status-pill is-${tone}`} type="button" onClick={onClick}>{content}</button>
    : <span className={`ui-status-pill is-${tone}`}>{content}</span>;
}
```

Move `ThemeSwitch` from `App.tsx` unchanged in behavior, importing it from `./app/ThemeSwitch` wherever required. Do not let feature code import from `App.tsx`.

- [ ] **Step 4: Replace the current minimal variables with semantic tokens.**

Define the following exact token families in `theme.css` for both `paper` and `night`: `--bg-app`, `--bg-canvas`, `--surface-1`, `--surface-2`, `--text-primary`, `--text-secondary`, `--border-subtle`, `--accent`, `--accent-contrast`, `--success`, `--warning`, `--danger`, `--focus-ring`, `--shadow-float`. Use `box-sizing: border-box`, reset body margins, and provide this non-negotiable focus rule:

```css
:where(button, summary, [tabindex]):focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 3px;
}
```

- [ ] **Step 5: Verify the primitives and existing theme behavior.**

Run:

```powershell
pnpm.cmd test -- --run src/components/ui/ui.test.tsx src/app/theme.test.ts src/App.test.tsx
pnpm.cmd build
```

Expected: PASS; existing paper/night/system behavior remains unchanged.

## Task 3: Add the Desktop Application Shell and Honest API State

**Files:**
- Create: `src/app/navigation.ts`
- Create: `src/app/AppShell.tsx`
- Create: `src/app/AppShell.test.tsx`
- Modify: `src/App.tsx`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes: `StatusPill`, `ThemeSwitch`, `Comic`.
- Produces:

```ts
export type AppSection = "library" | "tasks" | "settings";
export interface ConnectionState {
  tone: "neutral" | "success" | "warning" | "error";
  label: string;
  detail: string;
}
export const initialConnectionState: ConnectionState = {
  tone: "neutral", label: "翻译服务未配置", detail: "前往设置配置 API",
};
```

- [ ] **Step 1: Write a failing shell test.**

Test that the library shell exposes only the available library navigation and an honest API status:

```tsx
render(<AppShell section="library" connection={initialConnectionState}><div>内容</div></AppShell>);
expect(screen.getByRole("navigation", { name: "主导航" })).toHaveTextContent("漫画库");
expect(screen.getByRole("button", { name: /翻译服务未配置/ })).toBeVisible();
expect(screen.queryByRole("link", { name: "收藏" })).not.toBeInTheDocument();
```

- [ ] **Step 2: Run the shell test to verify it fails.**

Run:

```powershell
pnpm.cmd test -- --run src/app/AppShell.test.tsx
```

Expected: FAIL because `AppShell` does not exist.

- [ ] **Step 3: Implement the shell.**

`AppShell` renders a 56px top bar with wordmark, current section label, spacer, `StatusPill`, and `ThemeSwitch`. In `library` section, it renders a 220px sidebar containing only `漫画库`, `最近阅读`, and `下载与任务` as in-page filter controls; do not render settings or favorites until their screens exist. Reader pages pass `immersive` and receive no persistent library sidebar.

Use the following layout contract:

```css
.app-shell { min-height: 100dvh; background: var(--bg-app); color: var(--text-primary); }
.app-topbar { height: 56px; display: flex; align-items: center; padding: 0 20px; border-bottom: 1px solid var(--border-subtle); }
.app-library-layout { display: grid; grid-template-columns: 220px minmax(0, 1fr); min-height: calc(100dvh - 56px); }
@media (max-width: 800px) { .app-library-layout { grid-template-columns: 64px minmax(0, 1fr); } .app-nav-label { display: none; } }
```

- [ ] **Step 4: Update `App` composition without changing feature data access.**

Wrap the library view in `AppShell`. When a comic is open, render `ReaderPage` as the immersive child and retain the existing back action. Pass `initialConnectionState`; clicking it may open a tooltip containing its `detail`, but must not claim a configured model.

- [ ] **Step 5: Verify shell and regressions.**

Run:

```powershell
pnpm.cmd test -- --run src/app/AppShell.test.tsx src/App.test.tsx
pnpm.cmd build
```

Expected: PASS; app starts in library and opening a comic still swaps to the reader.

## Task 4: Redesign the Library for Continue Reading and Import Confidence

**Files:**
- Create: `src/features/library/EmptyLibrary.tsx`
- Create: `src/features/library/ComicCard.tsx`
- Create: `src/features/library/LibraryPage.test.tsx`
- Modify: `src/features/library/LibraryPage.tsx`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes: `Comic`, `ReadingProgress`, `libraryStore`, `open` dialog, `IconButton`.
- Produces:

```ts
export interface LibraryCardItem { comic: Comic; progress?: ReadingProgress; }
export function ComicCard(props: { item: LibraryCardItem; onOpen: (comic: Comic) => void }): JSX.Element;
export function EmptyLibrary(props: { importing: boolean; onImportFolder: () => void; onImportFile: () => void }): JSX.Element;
```

- [ ] **Step 1: Write the failing library tests.**

Cover the empty state and a progress-aware card:

```tsx
it("offers both supported import paths in an empty library", () => {
  render(<EmptyLibrary importing={false} onImportFolder={vi.fn()} onImportFile={vi.fn()} />);
  expect(screen.getByRole("button", { name: "导入文件夹" })).toBeEnabled();
  expect(screen.getByRole("button", { name: "导入 CBZ、ZIP 或 PDF" })).toBeEnabled();
  expect(screen.getByText(/支持图片文件夹、CBZ、ZIP 和 PDF/)).toBeVisible();
});

it("shows an accurate continue-reading label", () => {
  render(<ComicCard item={{ comic, progress: { ...progress, pageIndex: 41 } }} onOpen={vi.fn()} />);
  expect(screen.getByText("读到第 42 / 100 页")).toBeVisible();
  expect(screen.getByRole("button", { name: "继续阅读《测试漫画》" })).toBeVisible();
});
```

- [ ] **Step 2: Run the library tests to verify they fail.**

Run:

```powershell
pnpm.cmd test -- --run src/features/library/LibraryPage.test.tsx
```

Expected: FAIL because `EmptyLibrary` and `ComicCard` do not exist.

- [ ] **Step 3: Implement progress-aware library loading.**

After `listComics()` resolves, derive cards with:

```ts
const comics = await libraryStore.listComics();
const items = await Promise.all(comics.map(async (comic) => ({
  comic,
  progress: await libraryStore.getProgress(comic.id),
})));
setItems(items);
```

If a single `getProgress` call rejects, retain the comic with `progress: undefined`; only a failed `listComics` is a page-level error. Preserve the current import error handling and refresh items after a successful import.

- [ ] **Step 4: Implement the visual hierarchy.**

`EmptyLibrary` must contain a short heading, one sentence about privacy/local reading, supported formats, and the two import actions. `ComicCard` uses a 2:3 cover area, title clamped to two lines, secondary metadata, a determinate progress bar when progress exists, and a full-card primary action with the accessible label `继续阅读《${comic.title}》`. Render the most recently updated item with progress as a `继续阅读` hero before the remaining responsive grid.

Use these CSS constraints:

```css
.library-content { max-width: 1600px; margin: 0 auto; padding: 32px clamp(20px, 4vw, 56px); }
.comic-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(168px, 1fr)); gap: 24px; }
.comic-cover { aspect-ratio: 2 / 3; object-fit: cover; background: var(--surface-2); }
.comic-progress > span { display: block; height: 4px; background: var(--accent); border-radius: 999px; }
```

- [ ] **Step 5: Verify import and reader handoff behavior.**

Run:

```powershell
pnpm.cmd test -- --run src/features/library/LibraryPage.test.tsx src/App.test.tsx
pnpm.cmd build
```

Expected: PASS; no duplicate import requests, cancellation stays silent, and a card opens the same `Comic` in the reader.

## Task 5: Implement Immersive Reader Chrome and Reading HUD

**Files:**
- Create: `src/features/reader/ReaderChrome.tsx`
- Create: `src/features/reader/ReaderChrome.test.tsx`
- Modify: `src/features/reader/ReaderPage.tsx`
- Modify: `src/features/reader/PageStrip.tsx`
- Delete: `src/features/reader/ReaderToolbar.tsx` only after imports are removed
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `src/app/theme.css`

**Interfaces:**
- Consumes: `Comic`, `ReadingMode`, `ReaderState`, `PageStrip` callbacks, `ThemeSwitch`, UI primitives.
- Produces:

```ts
export interface ReaderChromeProps {
  comic: Comic; pages: readonly string[]; pageIndex: number; pageCount: number;
  mode: ReadingMode; zoom: number; isFullscreen: boolean;
  onBack: () => void; onGoToPage: (pageIndex: number) => void;
  onModeChange: (mode: ReadingMode) => void; onZoomChange: (zoom: number) => void;
  onToggleFullscreen: () => void;
}
```

- [ ] **Step 1: Write the failing ReaderChrome tests.**

Cover control disclosure and thumbnail navigation:

```tsx
it("keeps the page canvas primary while the thumbnail rail is closed", () => {
  render(<ReaderChrome {...props} />);
  expect(screen.getByRole("complementary", { name: "页面缩略图" })).toHaveAttribute("data-open", "false");
  fireEvent.click(screen.getByRole("button", { name: "打开页面缩略图" }));
  expect(screen.getByRole("complementary", { name: "页面缩略图" })).toHaveAttribute("data-open", "true");
});

it("goes to a selected thumbnail page", () => {
  const onGoToPage = vi.fn();
  render(<ReaderChrome {...props} onGoToPage={onGoToPage} />);
  fireEvent.click(screen.getByRole("button", { name: "打开页面缩略图" }));
  fireEvent.click(screen.getByRole("button", { name: "第 8 页" }));
  expect(onGoToPage).toHaveBeenCalledWith(7);
});
```

- [ ] **Step 2: Run ReaderChrome tests to verify they fail.**

Run:

```powershell
pnpm.cmd test -- --run src/features/reader/ReaderChrome.test.tsx
```

Expected: FAIL because `ReaderChrome` does not exist.

- [ ] **Step 3: Implement ReaderChrome.**

Use a 56px floating top bar with Back, truncated title, thumbnail-rail `IconButton`, paged/continuous `SegmentedControl`, zoom actions, fullscreen, and `ThemeSwitch`. Keep translation display modes out of this task because no translation result contract exists yet.

Render a labelled left rail containing buttons with `<img src={convertFileSrc(page)} alt="第 ${index + 1} 页缩略图" />`. The current page button uses `aria-current="page"`. Do not lazy-load thumbnails in this first visual pass; page images are already locally available and all 100-page testing fixtures must remain responsive.

Render the HUD as a passive `<footer aria-label="阅读状态">` with `第 ${pageIndex + 1} / ${pageCount} 页 · ${mode === "paged" ? "翻页模式" : "连续模式"} · ${zoom}%`. It must not state that OCR, translation, or a model is active.

- [ ] **Step 4: Compose the chrome around PageStrip without changing reading semantics.**

In `ReaderPage`, keep `ReaderView` as the owner of reducer, scroll restoration, fullscreen synchronization, keyboard navigation, and debounced persistence. Replace `ReaderToolbar` with `ReaderChrome`; `PageStrip` remains the only component that renders reading page images. Ensure click-to-thumbnail in continuous mode calls the existing `goToPage` so it also requests `scrollIntoView`.

- [ ] **Step 5: Implement chrome visibility behavior.**

Track `controlsVisible` in `ReaderView`. Set it to true on pointer movement, focus within reader chrome, or any keyboard event. In non-fullscreen mode, hide chrome after 2200ms of no pointer interaction only if the thumbnail rail is closed; in fullscreen mode use the same delay regardless. Clearing the timeout on unmount is required. The reader canvas must not shift height when chrome hides; use an absolutely positioned top bar and a bottom HUD.

- [ ] **Step 6: Verify reader behavior and visual constraints.**

Run:

```powershell
pnpm.cmd test -- --run src/features/reader/ReaderChrome.test.tsx src/features/reader/ReaderPage.test.tsx src/features/reader/reader-reducer.test.ts
pnpm.cmd build
```

Expected: PASS; existing keyboard navigation, progress persistence, continuous virtualization, image retry, zoom, and fullscreen tests still pass.

## Task 6: End-to-End UI Regression and Accessibility Review

**Files:**
- Modify: `src/App.test.tsx`
- Modify: `src/features/library/LibraryPage.test.tsx`
- Modify: `src/features/reader/ReaderPage.test.tsx`
- Modify: `README.md`

**Interfaces:**
- Consumes: completed app shell, library, reader chrome, and existing mocked Tauri commands.
- Produces: documented, testable user-facing UI behavior.

- [ ] **Step 1: Add a full-flow test.**

Mock a single comic with saved progress, render `App`, then assert this sequence:

```tsx
expect(await screen.findByRole("button", { name: "继续阅读《测试漫画》" })).toBeVisible();
fireEvent.click(screen.getByRole("button", { name: "继续阅读《测试漫画》" }));
expect(await screen.findByRole("footer", { name: "阅读状态" })).toHaveTextContent("第 7 / 100 页");
fireEvent.click(screen.getByRole("button", { name: "打开页面缩略图" }));
expect(screen.getByRole("button", { name: "第 8 页" })).toBeVisible();
```

- [ ] **Step 2: Run the full-flow test to verify it fails before final wiring.**

Run:

```powershell
pnpm.cmd test -- --run src/App.test.tsx
```

Expected: FAIL until App mocks and feature wiring reflect the new card and reader controls.

- [ ] **Step 3: Make test selectors accessible rather than structural.**

Do not use `querySelector`, CSS class selectors, or text that is incidental to visual styling in the new regression test. Fix production roles/labels where the test exposes a missing accessible name.

- [ ] **Step 4: Document only current, working behavior.**

Replace the template README opening with: supported import formats, local-only reading/storage statement, the two reading modes, theme modes, and a short development command list. Do not document OCR, GPT-5, translation overlays, token accounting, or model downloads as implemented UI features in this plan.

- [ ] **Step 5: Run the complete frontend verification suite.**

Run:

```powershell
pnpm.cmd test -- --run
pnpm.cmd build
```

Expected: all tests pass and `dist/` is produced. Visually inspect both themes at 800px and 1440px wide, verifying that the reader canvas has no horizontal viewport scroll, focus rings remain visible, and no enabled control represents an unavailable feature.

## Deferred Plan: Translation Workspace, Settings, and Tasks

Do not start this work in the current plan. It needs stable frontend contracts for OCR result boxes, queued task snapshots, model download progress, translation result versions, current API configuration state, and user edits. Its separate implementation plan will add the right-side correction drawer, original/bilingual/replaced display mode selector, translation HUD stages, API status details, model downloader, settings screen, and diagnostics once those commands/events are exposed by Rust.
