import { useState, type ReactNode } from "react";

import { StatusPill } from "../components/ui/StatusPill";
import type { AppSection, ConnectionState } from "./navigation";
import { ThemeSwitch } from "./ThemeSwitch";

export interface AppShellProps {
  section: AppSection;
  connection: ConnectionState;
  sidebar?: ReactNode;
  children: ReactNode;
  onNavigate?: (section: "library" | "tasks" | "settings") => void;
}

const SECTION_LABELS: Record<AppSection, string> = {
  library: "漫画库",
  tasks: "下载与任务",
  settings: "设置",
};

export function AppShell({ section, connection, sidebar, children, onNavigate }: AppShellProps) {
  const [showConnectionDetail, setShowConnectionDetail] = useState(false);

  return (
    <div className="app-shell">
      <header className="app-topbar">
        <div className="app-brand">
          <h1>本地漫画</h1>
          <span>{SECTION_LABELS[section]}</span>
        </div>
        {onNavigate !== undefined && (
          <nav className="app-primary-navigation" aria-label="主导航">
            <button type="button" aria-current={section === "library" ? "page" : undefined} onClick={() => onNavigate("library")}>漫画库</button>
            <button type="button" aria-current={section === "tasks" ? "page" : undefined} onClick={() => onNavigate("tasks")}>下载与任务</button>
            <button type="button" aria-current={section === "settings" ? "page" : undefined} onClick={() => onNavigate("settings")}>设置</button>
          </nav>
        )}
        <div className="app-topbar-actions">
          <div className="app-connection">
            <StatusPill
              {...connection}
              onClick={() => setShowConnectionDetail((visible) => !visible)}
            />
            {showConnectionDetail && (
              <p className="app-connection-detail" role="status">
                {connection.detail}
              </p>
            )}
          </div>
          <ThemeSwitch />
        </div>
      </header>
      <div className={sidebar === undefined ? "app-content" : "app-library-layout"}>
        {sidebar !== undefined && <aside className="app-sidebar">{sidebar}</aside>}
        <main className="app-main">{children}</main>
      </div>
    </div>
  );
}
