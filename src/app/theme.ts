import {
  createContext,
  createElement,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";

export type ThemeName = "paper" | "night" | "system";

export type ResolvedTheme = "paper" | "night";

export function resolveTheme(
  preference: ThemeName,
  systemDark: boolean,
): ResolvedTheme {
  if (preference === "system") {
    return systemDark ? "night" : "paper";
  }
  return preference;
}

export interface ThemeContextValue {
  preference: ThemeName;
  resolvedTheme: ResolvedTheme;
  setPreference: (preference: ThemeName) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

function getSystemDark(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [preference, setPreference] = useState<ThemeName>("system");
  const [systemDark, setSystemDark] = useState<boolean>(getSystemDark);

  useEffect(() => {
    if (typeof window.matchMedia !== "function") {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) =>
      setSystemDark(event.matches);
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);

  const resolvedTheme = resolveTheme(preference, systemDark);

  useEffect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
  }, [resolvedTheme]);

  return createElement(
    ThemeContext.Provider,
    { value: { preference, resolvedTheme, setPreference } },
    children,
  );
}

export function useTheme(): ThemeContextValue {
  const value = useContext(ThemeContext);
  if (value === null) {
    throw new Error("useTheme 必须在 ThemeProvider 内使用");
  }
  return value;
}
