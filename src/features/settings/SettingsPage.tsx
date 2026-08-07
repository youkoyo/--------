import { useEffect, useState } from "react";

import type { ApiProtocol, TranslationSettings } from "../../lib/domain";
import { apiStore } from "../../lib/api-store";

export interface SettingsPageProps {
  onSettingsSaved?: (settings: TranslationSettings) => void;
}

const DEFAULT_SETTINGS: TranslationSettings = {
  baseUrl: "https://api.openai.com/v1",
  model: "gpt-5",
  protocol: "chatCompletions",
  autoTranslate: false,
  hasKey: false,
};

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

function protocolLabel(protocol: ApiProtocol): string {
  return protocol === "responses" ? "Responses API" : "Chat Completions";
}

export function SettingsPage({ onSettingsSaved }: SettingsPageProps) {
  const [settings, setSettings] = useState<TranslationSettings>(DEFAULT_SETTINGS);
  const [apiKey, setApiKey] = useState("");
  const [clearApiKey, setClearApiKey] = useState(false);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    apiStore.getSettings()
      .then((next) => {
        if (!cancelled) setSettings(next);
      })
      .catch((reason) => {
        if (!cancelled) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  function update<K extends keyof TranslationSettings>(key: K, value: TranslationSettings[K]) {
    setSettings((previous) => ({ ...previous, [key]: value }));
  }

  async function save() {
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const saved = await apiStore.saveSettings({
        baseUrl: settings.baseUrl,
        model: settings.model,
        protocol: settings.protocol,
        autoTranslate: settings.autoTranslate,
        apiKey: apiKey || undefined,
        clearApiKey,
      });
      setSettings(saved);
      setApiKey("");
      setClearApiKey(false);
      setNotice("设置已保存");
      onSettingsSaved?.(saved);
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setSaving(false);
    }
  }

  async function testConnection() {
    setTesting(true);
    setError(null);
    setNotice(null);
    try {
      const result = await apiStore.testConnection();
      setNotice(`连接成功：${result.model} · ${protocolLabel(result.protocol)}`);
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setTesting(false);
    }
  }

  return (
    <section className="settings-page" aria-labelledby="settings-title">
      <header className="settings-heading">
        <p className="eyebrow">ONLINE TRANSLATION</p>
        <h2 id="settings-title">翻译服务设置</h2>
        <p>连接你自己的 OpenAI 兼容接口。漫画图片不会上传，只有 OCR 文本和本作品术语表会用于翻译。</p>
      </header>
      {loading ? <p>正在加载设置…</p> : (
        <form className="settings-form" onSubmit={(event) => { event.preventDefault(); void save(); }}>
          <label>
            API Base URL
            <input value={settings.baseUrl} onChange={(event) => update("baseUrl", event.target.value)} autoComplete="url" />
          </label>
          <label>
            API Key
            <input
              type="password"
              value={apiKey}
              placeholder={settings.hasKey ? "已保存，留空不变" : "请输入 API Key"}
              onChange={(event) => setApiKey(event.target.value)}
              autoComplete="off"
            />
          </label>
          <label>
            模型名称
            <input value={settings.model} onChange={(event) => update("model", event.target.value)} />
          </label>
          <label>
            协议
            <select value={settings.protocol} onChange={(event) => update("protocol", event.target.value as ApiProtocol)}>
              <option value="chatCompletions">Chat Completions</option>
              <option value="responses">Responses API</option>
            </select>
          </label>
          <label className="settings-toggle">
            <input type="checkbox" checked={settings.autoTranslate} onChange={(event) => update("autoTranslate", event.target.checked)} />
            自动翻译新识别页面
          </label>
          <label className="settings-toggle">
            <input type="checkbox" checked={clearApiKey} onChange={(event) => setClearApiKey(event.target.checked)} />
            移除已保存 Key
          </label>
          {error !== null && <p role="alert" className="settings-message is-error">{error}</p>}
          {notice !== null && <p role="status" className="settings-message is-success">{notice}</p>}
          <div className="settings-actions">
            <button type="submit" disabled={saving}>{saving ? "正在保存" : "保存设置"}</button>
            <button type="button" disabled={testing || !settings.hasKey} onClick={() => void testConnection()}>
              {testing ? "正在测试" : "测试连接"}
            </button>
          </div>
        </form>
      )}
    </section>
  );
}
