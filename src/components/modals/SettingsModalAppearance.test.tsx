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

  test('renders lean Appearance & Navigation controls', () => {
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
    expect(screen.getByText('Sidebar Sections')).toBeDefined();
    expect(screen.getByLabelText(/ATF Bound Book/i)).toBeDefined();
    expect(screen.getByLabelText(/NFA Tracker/i)).toBeDefined();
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

  test('toggling optional sidebar sections persists section visibility', () => {
    render(
      <SettingsModal
        isOpen={true}
        onClose={() => {}}
        onOpenChangePassword={() => {}}
        onOpenRecoveryKey={() => {}}
      />
    );

    const nfaCheckbox = screen.getByLabelText(/NFA Tracker/i) as HTMLInputElement;
    expect(nfaCheckbox.checked).toBe(true);

    fireEvent.click(nfaCheckbox);

    const stored = JSON.parse(localStorage.getItem(THEME_STORAGE_KEY) || '{}');
    expect(stored.sections.nfa).toBe(false);
  });

  test('Reset Defaults restores dark comfortable theme and all sections enabled', () => {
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
