import type { StatusTone } from "../components/ui/StatusPill";
import type { TranslationSettings } from "../lib/domain";

export type AppSection = "library" | "tasks" | "settings";

export interface ConnectionState {
  tone: StatusTone;
  label: string;
  detail: string;
}

export const initialConnectionState: ConnectionState = {
  tone: "neutral",
  label: "翻译服务未配置",
  detail: "前往设置配置 API",
};

export function connectionFromSettings(settings: TranslationSettings | null): ConnectionState {
  if (settings?.hasKey !== true) return initialConnectionState;
  return {
    tone: "success",
    label: "翻译服务已配置",
    detail: `已配置 ${settings.model}；可在设置中测试连接。`,
  };
}
