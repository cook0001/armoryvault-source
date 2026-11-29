import { Settings, X } from 'lucide-react';
import React, { useCallback, useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import {
  getStoredTheme,
  resetThemeToDefault,
  saveTheme,
  type SectionVisibilityConfig,
  type ThemeConfig,
  type ThemeMode,
  type UiDensity,
} from '@/utils/themeEngine';
import {
  AboutLicenseSettingsSection,
  AppearanceSettingsSection,
  BackupSettingsSection,
  PreferencesSettingsSection,
  ReportsSettingsSection,
  SecuritySettingsSection,
} from '../settings';
import { CsvImportModal } from './CsvImportModal';
import { LicenseModal } from './LicenseModal';
import { UpdateModal } from './UpdateModal';

interface SettingsModalProps {
  isOpen: boolean;
  onClose: () => void;
  onLockVault?: () => void;
  onOpenSkuManager?: () => void;
  onOpenChangePassword: () => void;
  onOpenRecoveryKey: () => void;
  onOpenActivityLog?: () => void;
  onSettingsSaved?: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = React.memo(
  ({
    isOpen,
    onClose,
    onLockVault,
    onOpenChangePassword,
    onOpenRecoveryKey,
    onOpenActivityLog,
    onSettingsSaved,
  }) => {
    const [backupPath, setBackupPath] = useState<string | null>(null);
    const [showTotalSetupValue, setShowTotalSetupValue] = useState(false);
    const [showCollectionAnalytics, setShowCollectionAnalytics] = useState(false);
    const [isCsvImportOpen, setIsCsvImportOpen] = useState(false);
    const [isLicenseModalOpen, setIsLicenseModalOpen] = useState(false);
    const [isUpdateModalOpen, setIsUpdateModalOpen] = useState(false);
    const [theme, setTheme] = useState<ThemeConfig>(() => getStoredTheme());

    const loadSettings = useCallback(async () => {
      try {
        const [path, showSetupValue, showAnalytics] = await Promise.all([
          window.api?.getBackupFolder ? window.api.getBackupFolder() : Promise.resolve(null),
          window.api?.getConfig
            ? window.api.getConfig('showTotalSetupValue')
            : Promise.resolve(false),
          window.api?.getConfig
            ? window.api.getConfig('showCollectionAnalytics')
            : Promise.resolve(false),
        ]);
        if (path !== undefined) setBackupPath(path);
        setShowTotalSetupValue(Boolean(showSetupValue));
        setShowCollectionAnalytics(Boolean(showAnalytics));
        setTheme(getStoredTheme());
      } catch (e) {
        console.error('Failed to load settings:', e);
      }
    }, []);

    useEffect(() => {
      if (isOpen) {
        loadSettings();
      }
    }, [isOpen, loadSettings]);

    useEffect(() => {
      const handleThemeChange = (e: Event) => {
        const detail = (e as CustomEvent<ThemeConfig>).detail;
        if (detail) setTheme(detail);
      };
      window.addEventListener('armoryvault-theme-change', handleThemeChange);
      return () => window.removeEventListener('armoryvault-theme-change', handleThemeChange);
    }, []);

    const handleModeChange = (mode: ThemeMode) => {
      setTheme((prev) => ({ ...prev, mode }));
      void saveTheme({ mode });
    };

    const handleDensityChange = (density: UiDensity) => {
      setTheme((prev) => ({ ...prev, density }));
      void saveTheme({ density });
    };

    const handleStartupRouteChange = (startupRoute: string) => {
      setTheme((prev) => ({ ...prev, startupRoute }));
      void saveTheme({ startupRoute });
    };

    const handlePrivacyToggle = () => {
      const next = !theme.privacyMode;
      setTheme((prev) => ({ ...prev, privacyMode: next }));
      void saveTheme({ privacyMode: next });
    };

    const handleSectionToggle = (key: keyof SectionVisibilityConfig) => {
      const updatedSections = {
        ...theme.sections,
        [key]: !theme.sections[key],
      };
      setTheme((prev) => ({ ...prev, sections: updatedSections }));
      void saveTheme({ sections: updatedSections });
    };

    const handleResetTheme = async () => {
      if (window.confirm('Reset appearance, density, and sidebar visibility to defaults?')) {
        const fresh = await resetThemeToDefault();
        setTheme(fresh);
      }
    };

    const handleSelectBackup = async () => {
      if (window.api?.selectBackupFolder) {
        const path = await window.api.selectBackupFolder();
        if (path) setBackupPath(path);
      }
    };

    const handleCreateZipBackup = async () => {
      if (!window.api?.createZipBackup) return;
      try {
        const res: any = await window.api.createZipBackup();
        if (res === true || res?.success) {
          alert('Full encrypted backup archive (.zip) created.');
        } else if (!res?.canceled) {
          alert(`Failed to create backup archive${res?.error ? `: ${res.error}` : ''}`);
        }
      } catch (e: any) {
        alert(`Failed to create backup archive: ${e?.message || e}`);
      }
    };

    const handleRestoreBackup = async () => {
      if (!window.api?.restoreBackup) return;

      const confirmed = window.confirm(
        'Restore or import a database (.enc, .zip, .sqlite, .json, .csv)?\n\nA backup copy of your current v4 vault is saved automatically before restoring.'
      );
      if (!confirmed) return;

      try {
        const res = await window.api.restoreBackup();
        if (res.canceled) return;

        if (res.requiresLegacyPassword && res.filePath && window.api.importLegacyVaultFile) {
          const secret = window.prompt(
            'This is a legacy v2/v3 encrypted vault. Enter its password (or 64-char recovery code) to import its records into your v4 vault:'
          );
          if (!secret) return;
          const isHexKey = /^[0-9a-fA-F]{64}$/.test(secret.replace(/[\s-]/g, ''));
          const migrated = await window.api.importLegacyVaultFile(res.filePath, secret, isHexKey);
          if (migrated.success) {
            alert(migrated.message || 'Legacy vault imported into your v4 vault.');
            onClose();
            if (onSettingsSaved) onSettingsSaved();
            window.location.reload();
          } else {
            alert(`Failed to import legacy vault: ${migrated.error || 'Unknown error'}`);
          }
          return;
        }

        if (res.success) {
          if (res.requiresRelogin) {
            alert(
              res.message ||
                'Vault restored. The vault will now lock so you can unlock it with its password.'
            );
            if (onLockVault) {
              onLockVault();
            } else if (window.api.lockVault) {
              await window.api.lockVault();
            }
            onClose();
          } else {
            alert(res.message || 'Database imported into active vault.');
            onClose();
            if (onSettingsSaved) onSettingsSaved();
            window.location.reload();
          }
        } else {
          alert(`Failed to import database: ${res.error || 'Unknown error'}`);
        }
      } catch (e: any) {
        alert(`Error restoring or importing database: ${e?.message || e}`);
      }
    };

    if (!isOpen) return null;

    return createPortal(
      <>
        <div className="modal-overlay" onClick={onClose}>
          <div className="modal settings-modal-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="settings-modal-header">
              <div className="settings-modal-title-wrap">
                <Settings className="settings-modal-icon" size={20} />
                <div>
                  <h2 className="settings-modal-heading">Settings</h2>
                  <div className="settings-modal-subheading">
                    Vault encryption, appearance, backups, and exports
                  </div>
                </div>
              </div>
              <button
                type="button"
                className="btn-icon settings-close-btn"
                onClick={onClose}
                aria-label="Close Settings"
              >
                <X size={20} />
              </button>
            </div>

            <div className="settings-modal-body">
              <SecuritySettingsSection
                onOpenChangePassword={() => {
                  onClose();
                  onOpenChangePassword();
                }}
                onOpenRecoveryKey={() => {
                  onClose();
                  onOpenRecoveryKey();
                }}
              />

              <AppearanceSettingsSection
                theme={theme}
                onModeChange={handleModeChange}
                onDensityChange={handleDensityChange}
                onStartupRouteChange={handleStartupRouteChange}
                onPrivacyToggle={handlePrivacyToggle}
                onSectionToggle={handleSectionToggle}
                onResetTheme={handleResetTheme}
              />

              <BackupSettingsSection
                backupPath={backupPath}
                onSelectBackup={handleSelectBackup}
                onCreateZipBackup={handleCreateZipBackup}
                onRestoreBackup={handleRestoreBackup}
              />

              <ReportsSettingsSection onOpenCsvImport={() => setIsCsvImportOpen(true)} />

              <PreferencesSettingsSection
                onOpenActivityLog={
                  onOpenActivityLog
                    ? () => {
                        onClose();
                        onOpenActivityLog();
                      }
                    : undefined
                }
                showTotalSetupValue={showTotalSetupValue}
                onToggleSetupValue={async (checked) => {
                  setShowTotalSetupValue(checked);
                  if (window.api?.setConfig) {
                    await window.api.setConfig('showTotalSetupValue', checked);
                  }
                  if (onSettingsSaved) onSettingsSaved();
                }}
                showCollectionAnalytics={showCollectionAnalytics}
                onToggleAnalytics={async (checked) => {
                  setShowCollectionAnalytics(checked);
                  if (window.api?.setConfig) {
                    await window.api.setConfig('showCollectionAnalytics', checked);
                  }
                  if (onSettingsSaved) onSettingsSaved();
                }}
              />

              <AboutLicenseSettingsSection
                onOpenLicenseModal={() => setIsLicenseModalOpen(true)}
                onCheckForUpdates={() => setIsUpdateModalOpen(true)}
              />
            </div>

            <div className="modal-actions">
              <button type="button" className="btn-primary" onClick={onClose}>
                Done
              </button>
            </div>
          </div>
        </div>

        <CsvImportModal
          isOpen={isCsvImportOpen}
          onClose={() => setIsCsvImportOpen(false)}
          onImportComplete={() => {
            if (onSettingsSaved) onSettingsSaved();
            window.dispatchEvent(new Event('armoryvault-reload'));
          }}
        />

        <LicenseModal isOpen={isLicenseModalOpen} onClose={() => setIsLicenseModalOpen(false)} />

        {isUpdateModalOpen && (
          <UpdateModal
            isOpen={isUpdateModalOpen}
            onClose={() => setIsUpdateModalOpen(false)}
            autoCheckOnOpen={true}
          />
        )}
      </>,
      document.body
    );
  }
);
