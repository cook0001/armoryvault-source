/**
 * @vitest-environment jsdom
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { THEME_STORAGE_KEY } from '@/utils/themeEngine';
import { SettingsModal } from './SettingsModal';

describe('SettingsModal - Appearance & Navigation', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute('data-theme');
    document.documentElement.removeAttribute('data-density');
    document.documentElement.removeAttribute('data-privacy');

    window.api = {
      ...window.api,
      getBackupFolder: vi.fn().mockResolvedValue(null),
      getConfig: vi.fn().mockResolvedValue(null),
      setConfig: vi.fn().mockResolvedValue(undefined),
    } as any;
  });

  test('renders lean Appearance & Navigation controls without section toggles', () => {
    render(
      <SettingsModal
        isOpen={true}
        onClose={() => {}}
        onOpenChangePassword={() => {}}
        onOpenRecoveryKey={() => {}}
      />
    );

    expect(screen.getByText('Appearance & Navigation')).toBeDefined();
    expect(screen.getByText('Dark')).toBeDefined();
    expect(screen.getByText('Light')).toBeDefined();
    expect(screen.getByText('Comfortable')).toBeDefined();
    expect(screen.getByText('Compact')).toBeDefined();
    expect(screen.queryByText('Sidebar Sections')).toBeNull();

    const startupSelect = screen.getByLabelText('Default Startup View') as HTMLSelectElement;
    const optionTexts = Array.from(startupSelect.options).map((opt) => opt.textContent);
    expect(optionTexts).toContain('Maintenance');
    expect(optionTexts).toContain('Bound Book');
    expect(optionTexts).toContain('NFA Tracker');
    expect(optionTexts).toContain('Label Studio');
  });

  test('switching theme mode and density updates localStorage and document attributes', () => {
    render(
      <SettingsModal
        isOpen={true}
        onClose={() => {}}
        onOpenChangePassword={() => {}}
        onOpenRecoveryKey={() => {}}
      />
    );

    fireEvent.click(screen.getByText('Light'));
    fireEvent.click(screen.getByText('Compact'));

    const stored = JSON.parse(localStorage.getItem(THEME_STORAGE_KEY) || '{}');
    expect(stored.mode).toBe('light');
    expect(stored.density).toBe('compact');
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');
    expect(document.documentElement.getAttribute('data-density')).toBe('compact');
  });

  test('toggling Privacy Mode updates data-privacy and button label', () => {
    render(
      <SettingsModal
        isOpen={true}
        onClose={() => {}}
        onOpenChangePassword={() => {}}
        onOpenRecoveryKey={() => {}}
      />
    );

    fireEvent.click(screen.getByText('Disabled'));

    const stored = JSON.parse(localStorage.getItem(THEME_STORAGE_KEY) || '{}');
    expect(stored.privacyMode).toBe(true);
    expect(document.documentElement.getAttribute('data-privacy')).toBe('true');
    expect(screen.getByText('Enabled')).toBeDefined();
  });

  test('Reset Defaults restores dark comfortable theme', () => {
    window.confirm = vi.fn().mockReturnValue(true);

    render(
      <SettingsModal
        isOpen={true}
        onClose={() => {}}
        onOpenChangePassword={() => {}}
        onOpenRecoveryKey={() => {}}
      />
    );

    fireEvent.click(screen.getByText('Light'));
    expect(document.documentElement.getAttribute('data-theme')).toBe('light');

    fireEvent.click(screen.getByText('Reset Defaults'));

    expect(window.confirm).toHaveBeenCalled();
    const stored = JSON.parse(localStorage.getItem(THEME_STORAGE_KEY) || '{}');
    expect(stored.mode).toBe('dark');
    expect(document.documentElement.getAttribute('data-theme')).toBe('dark');
  });
});
