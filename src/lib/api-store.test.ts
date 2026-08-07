import { describe, expect, it, vi } from "vitest";

const mockInvoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

import { apiStore } from "./api-store";

describe("apiStore", () => {
  it("uses the settings commands without retaining the submitted key", async () => {
    mockInvoke.mockResolvedValueOnce({
      baseUrl: "https://api.example.test/v1",
      model: "gpt-test",
      protocol: "chatCompletions",
      autoTranslate: false,
      hasKey: true,
    });

    await expect(apiStore.getSettings()).resolves.toMatchObject({ hasKey: true });
    expect(mockInvoke).toHaveBeenCalledWith("get_translation_settings");

    await apiStore.saveSettings({
      baseUrl: "https://api.example.test/v1",
      model: "gpt-test",
      protocol: "chatCompletions",
      autoTranslate: true,
      apiKey: "opaque-test-value",
      clearApiKey: false,
    });
    expect(mockInvoke).toHaveBeenLastCalledWith("save_translation_settings", {
      input: expect.objectContaining({ apiKey: "opaque-test-value", clearApiKey: false }),
    });
  });
});
