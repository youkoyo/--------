import { invoke } from "@tauri-apps/api/core";

import type {
  SaveTranslationSettingsInput,
  TranslationConnectionResult,
  TranslationSettings,
} from "./domain";

export const apiStore = {
  getSettings(): Promise<TranslationSettings> {
    return invoke<TranslationSettings>("get_translation_settings");
  },

  saveSettings(input: SaveTranslationSettingsInput): Promise<TranslationSettings> {
    return invoke<TranslationSettings>("save_translation_settings", { input });
  },

  testConnection(): Promise<TranslationConnectionResult> {
    return invoke<TranslationConnectionResult>("test_translation_connection");
  },
};
