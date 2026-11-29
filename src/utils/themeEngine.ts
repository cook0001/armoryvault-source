export type ThemeMode = 'dark' | 'light';
export type UiDensity = 'comfortable' | 'compact';

export interface SectionVisibilityConfig {
  reloading: boolean;
  maintenance: boolean;
  boundBook: boolean;
  nfa: boolean;
  labels: boolean;
}

export interface ThemeConfig {
  mode: ThemeMode;
  density: UiDensity;
  privacyMode: boolean;
  sections: SectionVisibilityConfig;
  startupRoute: string;
}

export const DEFAULT_SECTIONS_CONFIG: SectionVisibilityConfig = {
  reloading: true,
  maintenance: true,
  boundBook: true,
  nfa: true,
  labels: true,
};

export const DEFAULT_THEME_CONFIG: ThemeConfig = {
  mode: 'dark',
  density: 'comfortable',
  privacyMode: false,
  sections: DEFAULT_SECTIONS_CONFIG,
  startupRoute: '/',
};

export const THEME_STORAGE_KEY = 'armoryvault_theme_config';

export const getStoredTheme = (): ThemeConfig => {
  try {
    const raw = localStorage.getItem(THEME_STORAGE_KEY);
    if (!raw) return DEFAULT_THEME_CONFIG;
    const parsed = JSON.parse(raw);
    const mode: ThemeMode = parsed.mode === 'light' ? 'light' : 'dark';
    const density: UiDensity = parsed.density === 'compact' ? 'compact' : 'comfortable';
    return {
      mode,
      density,
      privacyMode: Boolean(parsed.privacyMode),
      sections: {
        ...DEFAULT_SECTIONS_CONFIG,
        ...(parsed.sections || {}),
      },
      startupRoute: typeof parsed.startupRoute === 'string' ? parsed.startupRoute : '/',
    };
  } catch {
    return DEFAULT_THEME_CONFIG;
  }
};

export const applyTheme = (config: Partial<ThemeConfig>): ThemeConfig => {
  const current = getStoredTheme();
  const merged: ThemeConfig = {
    ...current,
    ...config,
    sections: {
      ...current.sections,
      ...(config.sections || {}),
    },
  };

  if (typeof document !== 'undefined') {
    const root = document.documentElement;
    root.setAttribute('data-theme', merged.mode);
    root.setAttribute('data-density', merged.density);
    root.setAttribute('data-privacy', String(merged.privacyMode));
  }

  return merged;
};

export const saveTheme = async (config: Partial<ThemeConfig>): Promise<ThemeConfig> => {
  const updated = applyTheme(config);
  try {
    localStorage.setItem(THEME_STORAGE_KEY, JSON.stringify(updated));
  } catch (e) {
    console.warn('Failed to write theme preferences to localStorage:', e);
  }

  if (typeof window !== 'undefined' && window.api?.setConfig) {
    try {
      await window.api.setConfig('theme_config', updated);
    } catch (e) {
      console.warn('Failed to persist theme preferences to vault:', e);
    }
  }

  if (typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent('armoryvault-theme-change', { detail: updated }));
  }

  return updated;
};

export const resetThemeToDefault = async (): Promise<ThemeConfig> => {
  return saveTheme(DEFAULT_THEME_CONFIG);
};

export const maskValue = (
  value: string | number | null | undefined,
  type: 'serial' | 'currency' | 'location' | 'text' = 'text',
  isPrivacyActive: boolean
): string => {
  if (value === null || value === undefined) return '';
  const str = String(value);

  if (!isPrivacyActive) return str;

  switch (type) {
    case 'serial':
      if (str.length <= 4) return '••••';
      return `${str.substring(0, 2)}••••${str.substring(str.length - 2)}`;
    case 'currency':
      return '$••••••';
    case 'location':
      return 'Vault Storage';
    case 'text':
    default:
      return '••••••••';
  }
};
