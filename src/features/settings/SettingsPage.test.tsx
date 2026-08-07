import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  getSettings: vi.fn(),
  saveSettings: vi.fn(),
  testConnection: vi.fn(),
}));

vi.mock("../../lib/api-store", () => ({
  apiStore: mocks,
}));

import { SettingsPage } from "./SettingsPage";

const SETTINGS = {
  baseUrl: "https://api.example.test/v1",
  model: "gpt-test",
  protocol: "chatCompletions" as const,
  autoTranslate: false,
  hasKey: true,
};

afterEach(() => {
  cleanup();
  mocks.getSettings.mockReset();
  mocks.saveSettings.mockReset();
  mocks.testConnection.mockReset();
});

describe("SettingsPage", () => {
  it("masks the saved key and clears the editable key after saving", async () => {
    mocks.getSettings.mockResolvedValue(SETTINGS);
    mocks.saveSettings.mockResolvedValue({ ...SETTINGS, autoTranslate: true });
    const onSettingsSaved = vi.fn();
    render(<SettingsPage onSettingsSaved={onSettingsSaved} />);

    const apiKey = await screen.findByLabelText("API Key");
    expect(apiKey).toHaveAttribute("type", "password");
    expect(apiKey).toHaveAttribute("placeholder", "已保存，留空不变");
    fireEvent.change(apiKey, { target: { value: "opaque-test-value" } });
    fireEvent.click(screen.getByLabelText("自动翻译新识别页面"));
    fireEvent.click(screen.getByRole("button", { name: "保存设置" }));

    await waitFor(() => expect(mocks.saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({ apiKey: "opaque-test-value", autoTranslate: true, clearApiKey: false }),
    ));
    expect(apiKey).toHaveValue("");
    expect(screen.getByText("设置已保存")).toBeVisible();
    expect(onSettingsSaved).toHaveBeenCalledWith(expect.objectContaining({ hasKey: true }));
  });

  it("shows connection success and a readable failure without exposing the key", async () => {
    mocks.getSettings.mockResolvedValue(SETTINGS);
    mocks.testConnection
      .mockResolvedValueOnce({ model: "gpt-5", protocol: "responses" })
      .mockRejectedValueOnce(new Error("翻译服务返回错误（HTTP 401）"));
    render(<SettingsPage />);
    await screen.findByLabelText("API Key");

    fireEvent.click(screen.getByRole("button", { name: "测试连接" }));
    expect(await screen.findByText("连接成功：gpt-5 · Responses API")).toBeVisible();

    fireEvent.click(screen.getByRole("button", { name: "测试连接" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("HTTP 401");
    expect(screen.queryByText("opaque-test-value")).not.toBeInTheDocument();
  });
});
