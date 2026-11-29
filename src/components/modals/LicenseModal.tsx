import { Check, Copy, FileText, X } from 'lucide-react';
import React, { useState } from 'react';
import { createPortal } from 'react-dom';
import { LICENSE_METADATA, LICENSE_SECTIONS } from '@/constants/eula';

interface LicenseModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const LicenseModal: React.FC<LicenseModalProps> = ({ isOpen, onClose }) => {
  const [copied, setCopied] = useState(false);

  if (!isOpen) return null;

  const handleCopyLicense = () => {
    const fullText = [
      `ArmoryVault — ${LICENSE_METADATA.licenseName}`,
      LICENSE_METADATA.copyright,
      '',
      ...LICENSE_SECTIONS.map((s) => `${s.title}\n${s.content}\n`),
    ].join('\n');

    navigator.clipboard.writeText(fullText);
    setCopied(true);
    setTimeout(() => setCopied(false), 2500);
  };

  return createPortal(
    <div className="modal-overlay" onClick={onClose}>
      <div
        className="modal modal-license-dialog"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-labelledby="license-dialog-title"
      >
        <div className="settings-modal-header">
          <div className="settings-modal-title-wrap">
            <FileText className="settings-modal-icon text-accent" size={20} />
            <div>
              <h2 id="license-dialog-title" className="settings-modal-heading">
                License &amp; Safety Notices
              </h2>
              <div className="settings-modal-subheading">
                {LICENSE_METADATA.licenseName} &bull; {LICENSE_METADATA.copyright}
              </div>
            </div>
          </div>
          <button
            type="button"
            className="btn-icon settings-close-btn"
            onClick={onClose}
            aria-label="Close License Dialog"
          >
            <X size={20} />
          </button>
        </div>

        <div className="license-body-scroll">
          <div className="license-sections-container">
            {LICENSE_SECTIONS.map((sec) => (
              <div key={sec.title} className="license-section-block">
                <h4 className="license-section-heading">{sec.title}</h4>
                <p className="license-section-text">{sec.content}</p>
              </div>
            ))}
          </div>
        </div>

        <div className="modal-actions license-footer-actions">
          <button
            type="button"
            className="btn-secondary license-copy-btn"
            onClick={handleCopyLicense}
          >
            {copied ? <Check size={16} /> : <Copy size={16} />}
            <span>{copied ? 'Copied License' : 'Copy License Text'}</span>
          </button>
          <button type="button" className="btn-primary" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>,
    document.body
  );
};
