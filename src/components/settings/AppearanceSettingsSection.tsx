import { Eye, EyeOff, Moon, Palette, RotateCcw, Sun } from 'lucide-react';
import React from 'react';
import type {
  SectionVisibilityConfig,
  ThemeConfig,
  ThemeMode,
  UiDensity,
} from '@/utils/themeEngine';

interface AppearanceSettingsSectionProps {
  theme: ThemeConfig;
  onModeChange: (mode: ThemeMode) => void;
  onDensityChange: (density: UiDensity) => void;
  onStartupRouteChange: (startupRoute: string) => void;
  onPrivacyToggle: () => void;
  onSectionToggle: (key: keyof SectionVisibilityConfig) => void;
  onResetTheme: () => void;
}

const OPTIONAL_SECTIONS: Array<{
  key: keyof SectionVisibilityConfig;
  label: string;
  description: string;
}> = [
  {
    key: 'reloading',
    label: 'Reloading Components',
    description: 'Powder, primers, brass, bullets, and handload batch stock deduction.',
  },
  {
    key: 'maintenance',
    label: 'Maintenance',
    description: 'Service schedules, parts ledger, optic zero records, and armorer work orders.',
  },
  {
    key: 'boundBook',
    label: 'ATF Bound Book',
    description: 'Acquisition & Disposition (A&D) compliance ledger.',
  },
  {
    key: 'nfa',
    label: 'NFA Tracker',
    description: 'Form 1, Form 4, SBR, and suppressor tax stamp tracking.',
  },
  {
    key: 'labels',
    label: 'Label Studio',
    description: 'Batch QR and storage label sheets for printing.',
  },
];

export const AppearanceSettingsSection: React.FC<AppearanceSettingsSectionProps> = ({
  theme,
  onModeChange,
  onDensityChange,
  onStartupRouteChange,
  onPrivacyToggle,
  onSectionToggle,
  onResetTheme,
}) => {
  return (
    <div className="settings-section-card">
      <div className="settings-section-title-row">
        <div className="settings-section-header">
          <Palette size={18} className="settings-section-icon" />
          <h3 className="settings-section-title">Appearance &amp; Navigation</h3>
        </div>
        <button
          type="button"
          className="btn-secondary settings-reset-defaults-btn"
          onClick={onResetTheme}
        >
          <RotateCcw size={13} />
          <span>Reset Defaults</span>
        </button>
      </div>
      <p className="settings-section-desc">
        Configure surface theme, layout density, privacy masking, and which optional ledgers appear
        in the sidebar.
      </p>

      <div className="settings-sub-group">
        <div className="settings-group-label">Theme</div>
        <div className="settings-segmented-row">
          <button
            type="button"
            className={`settings-segment-btn ${theme.mode === 'dark' ? 'active' : ''}`}
            onClick={() => onModeChange('dark')}
          >
            <Moon size={14} />
            <span>Dark</span>
          </button>
          <button
            type="button"
            className={`settings-segment-btn ${theme.mode === 'light' ? 'active' : ''}`}
            onClick={() => onModeChange('light')}
          >
            <Sun size={14} />
            <span>Light</span>
          </button>
        </div>
      </div>

      <div className="settings-sub-group">
        <div className="settings-group-label">Density</div>
        <div className="settings-segmented-row">
          <button
            type="button"
            className={`settings-segment-btn ${theme.density === 'comfortable' ? 'active' : ''}`}
            onClick={() => onDensityChange('comfortable')}
          >
            <span>Comfortable</span>
          </button>
          <button
            type="button"
            className={`settings-segment-btn ${theme.density === 'compact' ? 'active' : ''}`}
            onClick={() => onDensityChange('compact')}
          >
            <span>Compact</span>
          </button>
        </div>
      </div>

      <div className="settings-sub-group">
        <div className="settings-group-label">Privacy Mode</div>
        <div className="settings-card-tray">
          <div className="settings-toggle-row">
            <div>
              <strong>Mask Sensitive Values</strong>
              <p className="settings-helper-text">
                Obscures serial numbers, purchase values, and storage locations across the UI.
              </p>
            </div>
            <button
              type="button"
              className={`btn-secondary ${theme.privacyMode ? 'privacy-active-badge' : ''}`}
              onClick={onPrivacyToggle}
            >
              {theme.privacyMode ? <EyeOff size={15} /> : <Eye size={15} />}
              <span>{theme.privacyMode ? 'Enabled' : 'Disabled'}</span>
            </button>
          </div>
        </div>
      </div>

      <div className="settings-sub-group">
        <div className="settings-group-label">Sidebar Sections</div>
        <div className="settings-card-tray">
          {OPTIONAL_SECTIONS.map((sec, idx) => (
            <label
              key={sec.key}
              className={`settings-checkbox-label ${idx > 0 ? 'settings-checkbox-divider' : ''}`}
            >
              <input
                type="checkbox"
                checked={theme.sections[sec.key]}
                onChange={() => onSectionToggle(sec.key)}
                className="settings-checkbox-input"
              />
              <div>
                <strong>{sec.label}</strong>
                <div className="settings-helper-text">{sec.description}</div>
              </div>
            </label>
          ))}
        </div>
      </div>

      <div className="settings-sub-group">
        <label className="settings-group-label" htmlFor="startup-route-select">
          Default Startup View
        </label>
        <select
          id="startup-route-select"
          className="form-input"
          value={theme.startupRoute}
          onChange={(e) => onStartupRouteChange(e.target.value)}
        >
          <option value="/">Dashboard</option>
          <option value="/ammo">Ammunition</option>
          <option value="/accessories">Accessories</option>
          <option value="/storage">Storage</option>
          {theme.sections.maintenance && <option value="/maintenance">Maintenance</option>}
          {theme.sections.boundBook && <option value="/bound-book">Bound Book</option>}
          {theme.sections.nfa && <option value="/nfa-tracker">NFA Tracker</option>}
        </select>
      </div>
    </div>
  );
};
