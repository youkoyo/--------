import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { ModelPackageSnapshot } from "./domain";

export const modelStore = {
  listPackages(): Promise<ModelPackageSnapshot[]> {
    return invoke<ModelPackageSnapshot[]>("list_model_packages");
  },

  queuePackage(packageId: string): Promise<void> {
    return invoke<void>("queue_model_package", { packageId });
  },

  cancelPackage(packageId: string): Promise<void> {
    return invoke<void>("cancel_model_package", { packageId });
  },

  subscribe(listener: (snapshots: ModelPackageSnapshot[]) => void) {
    return listen<ModelPackageSnapshot[]>("model-download-progress", (event) => listener(event.payload));
  },
};
