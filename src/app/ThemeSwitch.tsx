import { type ThemeName, useTheme } from "./theme";

const THEME_OPTIONS: { value: ThemeName; label: string }[] = [
  { value: "paper", label: "纸张晨光" },
  { value: "night", label: "蓝调夜航" },
  { value: "system", label: "跟随系统" },
];

export function ThemeSwitch() {
  const { preference, setPreference } = useTheme();

  return (
    <div role="group" aria-label="主题切换" className="theme-switch">
      {THEME_OPTIONS.map((option) => (
        <button
          key={option.value}
          type="button"
          aria-pressed={preference === option.value}
          onClick={() => setPreference(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
