import { beforeEach, describe, expect, it, vi } from "vitest";

import { modelStore } from "./model-store";

const mockInvoke = vi.fn();
const mockListen = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => mockInvoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: (...args: unknown[]) => mockListen(...args) }));

describe("modelStore", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    mockListen.mockReset();
  });

  it("queues and cancels only by package id", async () => {
    mockInvoke.mockResolvedValue(undefined);

    await modelStore.queuePackage("japanese-ocr");
    await modelStore.cancelPackage("japanese-ocr");

    expect(mockInvoke).toHaveBeenNthCalledWith(1, "queue_model_package", { packageId: "japanese-ocr" });
    expect(mockInvoke).toHaveBeenNthCalledWith(2, "cancel_model_package", { packageId: "japanese-ocr" });
  });

  it("forwards snapshots from the model progress event", async () => {
    let listener: ((event: { payload: unknown[] }) => void) | undefined;
    const unlisten = vi.fn();
    mockListen.mockImplementation(async (_name: string, callback: typeof listener) => {
      listener = callback;
      return unlisten;
    });
    const onSnapshots = vi.fn();

    const stop = await modelStore.subscribe(onSnapshots);
    listener?.({ payload: [{ id: "english-ocr", status: "downloading" }] });
    await stop();

    expect(mockListen).toHaveBeenCalledWith("model-download-progress", expect.any(Function));
    expect(onSnapshots).toHaveBeenCalledWith([{ id: "english-ocr", status: "downloading" }]);
    expect(unlisten).toHaveBeenCalledTimes(1);
  });
});
