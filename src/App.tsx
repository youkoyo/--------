import { useEffect, useState } from "react";

import { ThemeProvider } from "./app/theme";
import { AppShell } from "./app/AppShell";
import { connectionFromSettings } from "./app/navigation";
import { LibraryPage, type LibraryFilter } from "./features/library/LibraryPage";
import { ReaderPage } from "./features/reader/ReaderPage";
import { TaskCenterPage } from "./features/tasks/TaskCenterPage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { apiStore } from "./lib/api-store";
import type { Comic, TranslationSettings } from "./lib/domain";

type View = { kind: "library" } | { kind: "tasks"; focusPackageId?: string } | { kind: "settings" } | { kind: "reader"; comic: Comic };

function App() {
  const [view, setView] = useState<View>({ kind: "library" });
  const [libraryFilter, setLibraryFilter] = useState<LibraryFilter>("all");
  const [translationSettings, setTranslationSettings] = useState<TranslationSettings | null>(null);
  useEffect(() => {
    void apiStore.getSettings().then(setTranslationSettings).catch(() => {});
  }, []);
  const connection = connectionFromSettings(translationSettings);
  const navigate = (section: "library" | "tasks" | "settings") => {
    setView(section === "library" ? { kind: "library" } : section === "tasks" ? { kind: "tasks" } : { kind: "settings" });
  };

  return (
    <ThemeProvider>
      {view.kind === "library" && (
        <AppShell section="library" connection={connection} onNavigate={navigate} sidebar={
          <nav className="library-navigation" aria-label="主导航">
            <button type="button" aria-current={libraryFilter === "all" ? "page" : undefined} onClick={() => setLibraryFilter("all")}>漫画库</button>
            <button type="button" aria-current={libraryFilter === "recent" ? "page" : undefined} onClick={() => setLibraryFilter("recent")}>最近阅读</button>
          </nav>
        }>
          <LibraryPage filter={libraryFilter} onOpenComic={(comic) => setView({ kind: "reader", comic })} />
        </AppShell>
      )}
      {view.kind === "tasks" && (
        <AppShell section="tasks" connection={connection} onNavigate={navigate}>
          <TaskCenterPage focusPackageId={view.focusPackageId} />
        </AppShell>
      )}
      {view.kind === "settings" && (
        <AppShell section="settings" connection={connection} onNavigate={navigate}>
          <SettingsPage onSettingsSaved={setTranslationSettings} />
        </AppShell>
      )}
      {view.kind === "reader" && (
        <ReaderPage comic={view.comic} onBack={() => setView({ kind: "library" })} onOpenModelTasks={(focusPackageId) => setView({ kind: "tasks", focusPackageId })} />
      )}
    </ThemeProvider>
  );
}

export default App;
