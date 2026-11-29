import { beforeEach, describe, expect, it } from 'vitest';
import {
  applyTheme,
  DEFAULT_SECTIONS_CONFIG,
  DEFAULT_THEME_CONFIG,
  getStoredTheme,
  maskValue,
  resetThemeToDefault,
  saveTheme,
  THEME_STORAGE_KEY,
} from './themeEngine';

describe('ThemeEngine', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute('data-theme');
    document.documentElement.removeAttribute('data-density');
    document.documentElement.removeAttribute('data-privacy');
  });

  describe('Theme Application & Storage', () => {
    it('falls back to default flat dark config when localStorage is empty', () => {
      const theme = getStoredTheme();
      expect(theme).toEqual(DEFAULT_THEME_CONFIG);
      expect(theme.mode).toBe('dark');
      expect(theme.density).toBe('comfortable');
      expect(theme.privacyMode).toBe(false);
      expect(theme.sections).toEqual(DEFAULT_SECTIONS_CONFIG);
    });

    it('applies theme, density, and privacy attributes to document.documentElement', () => {
      applyTheme({
        mode: 'light',
        density: 'compact',
        privacyMode: true,
      });

      expect(document.documentElement.getAttribute('data-theme')).toBe('light');
      expect(document.documentElement.getAttribute('data-density')).toBe('compact');
      expect(document.documentElement.getAttribute('data-privacy')).toBe('true');
    });

    it('persists mode, density, and optional sidebar section visibility via saveTheme', async () => {
      await saveTheme({
        mode: 'light',
        density: 'compact',
        sections: { ...DEFAULT_SECTIONS_CONFIG, nfa: false, boundBook: false },
      });
      const stored = JSON.parse(localStorage.getItem(THEME_STORAGE_KEY) || '{}');
      expect(stored.mode).toBe('light');
      expect(stored.density).toBe('compact');
      expect(stored.sections.nfa).toBe(false);
      expect(stored.sections.boundBook).toBe(false);
      expect(stored.sections.maintenance).toBe(true);
    });

    it('resets preferences to defaults via resetThemeToDefault', async () => {
      await saveTheme({
        mode: 'light',
        density: 'compact',
        privacyMode: true,
        sections: { ...DEFAULT_SECTIONS_CONFIG, reloading: false },
      });
      await resetThemeToDefault();
      const theme = getStoredTheme();
      expect(theme).toEqual(DEFAULT_THEME_CONFIG);
      expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
      expect(document.documentElement.getAttribute('data-density')).toBe('comfortable');
      expect(document.documentElement.getAttribute('data-privacy')).toBe('false');
    });
  });

  describe('Privacy Masking', () => {
    it('returns raw values when privacy mode is inactive', () => {
      expect(maskValue('SN-987654321', 'serial', false)).toBe('SN-987654321');
      expect(maskValue('$1,250.00', 'currency', false)).toBe('$1,250.00');
      expect(maskValue('Gun Safe #1', 'location', false)).toBe('Gun Safe #1');
    });

    it('masks serial numbers, currency, and storage locations when privacy mode is active', () => {
      expect(maskValue('SN-987654321', 'serial', true)).toBe('SN••••21');
      expect(maskValue('1234', 'serial', true)).toBe('••••');
      expect(maskValue('$1,250.00', 'currency', true)).toBe('$••••••');
      expect(maskValue(4500, 'currency', true)).toBe('$••••••');
      expect(maskValue('Master Bedroom Safe', 'location', true)).toBe('Vault Storage');
    });

    it('handles empty or null inputs gracefully', () => {
      expect(maskValue(null, 'serial', true)).toBe('');
      expect(maskValue(undefined, 'currency', true)).toBe('');
    });
  });
});
