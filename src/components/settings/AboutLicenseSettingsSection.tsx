import { FileText, RefreshCw, ShieldCheck } from 'lucide-react';
import React from 'react';
import { LICENSE_METADATA } from '@/constants/eula';

interface AboutLicenseSettingsSectionProps {
  onOpenLicenseModal: () => void;
  onCheckForUpdates: () => void;
}

export const AboutLicenseSettingsSection: React.FC<AboutLicenseSettingsSectionProps> = ({
  onOpenLicenseModal,
  onCheckForUpdates,
}) => {
  return (
    <div className="settings-section-card">
      <div className="settings-section-header">
        <ShieldCheck size={18} className="settings-section-icon" />
        <h3 className="settings-section-title">License &amp; Updates</h3>
      </div>
      <p className="settings-section-desc">
        ArmoryVault is open-source desktop software under the BSD 3-Clause License. Vault records
        and attachments are encrypted locally with Argon2id and AES-256-GCM.
      </p>

      <div className="settings-about-metadata-card">
        <div className="settings-about-row">
          <span className="settings-about-label">License</span>
          <span>{LICENSE_METADATA.licenseName}</span>
        </div>
        <div className="settings-about-row">
          <span className="settings-about-label">Storage Security</span>
          <span>Argon2id + AES-256-GCM (v4 vault &amp; encrypted attachments)</span>
        </div>
        <div className="settings-about-row">
          <span className="settings-about-label">Network Policy</span>
          <span>Offline by default; manual GitHub update checks &amp; UPC lookups only</span>
        </div>
        <div className="settings-about-row">
          <span className="settings-about-label">Copyright</span>
          <span className="settings-about-val-muted">{LICENSE_METADATA.copyright}</span>
        </div>
      </div>

      <div className="settings-action-grid">
        <button
          type="button"
          className="btn-primary settings-btn-inner"
          onClick={onCheckForUpdates}
        >
          <RefreshCw size={16} />
          <span>Check for Updates</span>
        </button>
        <button
          type="button"
          className="btn-secondary settings-btn-inner"
          onClick={onOpenLicenseModal}
        >
          <FileText size={16} />
          <span>View License &amp; Notices</span>
        </button>
      </div>
    </div>
  );
};
