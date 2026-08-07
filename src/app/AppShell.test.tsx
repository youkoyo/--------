import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ThemeProvider } from "./theme";
import { AppShell } from "./AppShell";
import { initialConnectionState } from "./navigation";

describe("AppShell", () => {
  it("renders provided working navigation and an honest API status", () => {
    render(
      <ThemeProvider>
        <AppShell
          section="library"
          connection={initialConnectionState}
          sidebar={
            <nav aria-label="主导航">
              <button type="button">漫画库</button>
              <button type="button">最近阅读</button>
              <button type="button">下载与任务</button>
            </nav>
          }
        >
          <div>漫画内容</div>
        </AppShell>
      </ThemeProvider>,
    );

    expect(screen.getByRole("navigation", { name: "主导航" })).toHaveTextContent(
      "漫画库",
    );
    expect(
      screen.getByRole("button", { name: /翻译服务未配置/ }),
    ).toBeVisible();
    expect(screen.queryByRole("button", { name: "收藏" })).not.toBeInTheDocument();
  });

  it("includes settings in the working primary navigation", () => {
    const onNavigate = vi.fn();
    render(
      <ThemeProvider>
        <AppShell section="library" connection={initialConnectionState} onNavigate={onNavigate}>
          <div>漫画内容</div>
        </AppShell>
      </ThemeProvider>,
    );

    fireEvent.click(screen.getByRole("button", { name: "设置" }));
    expect(onNavigate).toHaveBeenCalledWith("settings");
  });
});
