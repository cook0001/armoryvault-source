import {
  AlertCircle,
  AlertTriangle,
  ArrowRight,
  Check,
  Copy,
  Eye,
  EyeOff,
  KeyRound,
  Lock,
  Shield,
  UploadCloud,
} from 'lucide-react';
import React, { useState } from 'react';

interface Props {
  isSetup: boolean;
  hasLegacyVault?: boolean;
  onUnlocked: () => void;
}

export const VaultLogin: React.FC<Props> = ({ isSetup, hasLegacyVault = false, onUnlocked }) => {
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [showConfirmPassword, setShowConfirmPassword] = useState(false);
  const [capsLockActive, setCapsLockActive] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState('');
  const [recoveryCode, setRecoveryCode] = useState('');
  const [showRecoveryCode, setShowRecoveryCode] = useState(false);
  const [copiedRecovery, setCopiedRecovery] = useState(false);
  const [useRecovery, setUseRecovery] = useState(false);

  // One-way legacy v2/v3 vault migration mode
  const [isMigratingLegacy, setIsMigratingLegacy] = useState(false);
  const [legacySecret, setLegacySecret] = useState('');
  const [legacyUseRecovery, setLegacyUseRecovery] = useState(false);

  const handleKeyEvent = (e: React.KeyboardEvent) => {
    setCapsLockActive(e.getModifierState('CapsLock'));
  };

  const handleRestoreDatabase = async () => {
    if (!window.api?.restoreBackup) return;
    setError('');
    try {
      const res = await window.api.restoreBackup();
      if (res.canceled) return;
      if (res.requiresLegacyPassword) {
        setError(
          res.message ||
            'Legacy v2/v3 vault detected. Create or unlock your v4 vault first, then import the legacy .enc file from Settings.'
        );
        return;
      }
      if (res.success) {
        alert(
          res.message ||
            'Vault backup restored. Unlock with that vault password to continue.'
        );
        window.location.reload();
      } else {
        setError(res.error || 'Failed to restore backup.');
      }
    } catch (e: any) {
      setError(typeof e === 'string' ? e : e?.message || 'Error restoring backup.');
    }
  };

  const handleSetup = async (e: React.FormEvent) => {
    e.preventDefault();
    if (password.length < 8) {
      setError('Password must be at least 8 characters long.');
      return;
    }
    if (password !== confirmPassword) {
      setError('Passwords do not match.');
      return;
    }

    setIsSubmitting(true);
    setError('');
    try {
      const code = await window.api.setupVault(password);
      setRecoveryCode(code);
    } catch (err: any) {
      setError(typeof err === 'string' ? err : err?.message || 'Failed to create encrypted vault.');
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleMigrateLegacy = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!window.api?.migrateLegacyVault) return;
    if (!legacySecret.trim()) {
      setError('Enter your legacy v2/v3 vault password or recovery code.');
      return;
    }
    if (password.length < 8) {
      setError('New v4 password must be at least 8 characters long.');
      return;
    }
    if (password !== confirmPassword) {
      setError('New passwords do not match.');
      return;
    }

    setIsSubmitting(true);
    setError('');
    try {
      const code = await window.api.migrateLegacyVault(
        legacySecret.trim(),
        legacyUseRecovery,
        password
      );
      setRecoveryCode(code);
    } catch (err: any) {
      setError(typeof err === 'string' ? err : err?.message || 'Failed to migrate legacy vault.');
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setIsSubmitting(true);

    try {
      if (useRecovery) {
        const success = await window.api.unlockWithRecoveryCode(password.trim());
        if (success) {
          onUnlocked();
        } else {
          setError('Invalid recovery key.');
        }
      } else {
        const success = await window.api.unlockVault(password);
        if (success) {
          onUnlocked();
        } else {
          setError('Incorrect master password.');
        }
      }
    } catch (err: any) {
      setError(typeof err === 'string' ? err : err?.message || 'Failed to unlock vault.');
    } finally {
      setIsSubmitting(false);
    }
  };

  if (recoveryCode) {
    return (
      <div className="vault-recovery-screen">
        <div className="card vault-recovery-card">
          <div className="vault-icon-badge vault-icon-badge-warning">
            <AlertTriangle size={28} />
          </div>
          <h2 className="vault-recovery-title">Save Your Recovery Key</h2>
          <p className="vault-recovery-desc">
            Your vault is encrypted locally using Argon2id and AES-256-GCM. If you lose your
            master password, this 64-character recovery key is the only way to recover your data.
            Write it down and store it offline.
          </p>

          <div className="vault-recovery-code-box">
            <span className="vault-recovery-code-text">
              {showRecoveryCode
                ? recoveryCode
                : '•••••••• •••••••• •••••••• •••••••• •••••••• •••••••• •••••••• ••••••••'}
            </span>
            <div className="vault-recovery-code-actions">
              <button
                type="button"
                className="btn-icon"
                onClick={() => setShowRecoveryCode(!showRecoveryCode)}
                title={showRecoveryCode ? 'Hide recovery key' : 'Reveal recovery key'}
              >
                {showRecoveryCode ? <EyeOff size={18} /> : <Eye size={18} />}
              </button>
              <button
                type="button"
                className="btn-icon"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(recoveryCode);
                    setCopiedRecovery(true);
                    setTimeout(() => setCopiedRecovery(false), 2000);
                  } catch {
                    // Clipboard permission unavailable
                  }
                }}
                title={copiedRecovery ? 'Copied recovery key' : 'Copy recovery key'}
              >
                {copiedRecovery ? <Check size={18} /> : <Copy size={18} />}
              </button>
            </div>
          </div>

          <button
            type="button"
            className="btn-primary vault-recovery-action-btn"
            onClick={onUnlocked}
          >
            <span>Continue to Vault</span>
            <ArrowRight size={16} />
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="vault-login-screen">
      <div className="card vault-login-card">
        <div className="vault-icon-badge">
          <Shield size={28} />
        </div>

        <h1 className="vault-login-title">ArmoryVault</h1>
        <p className="vault-login-subtitle">
          {!isSetup
            ? isMigratingLegacy
              ? 'Upgrade your legacy v2/v3 vault to the v4 encrypted format (Argon2id + AES-256-GCM).'
              : 'Create a master password to encrypt your local inventory and attachments.'
            : useRecovery
              ? 'Enter your 64-character recovery key to unlock your vault.'
              : 'Enter your master password to unlock your local vault.'}
        </p>

        {!isSetup && hasLegacyVault && !isMigratingLegacy && (
          <div className="vault-legacy-notice">
            <div>
              <strong>Legacy v2/v3 vault detected</strong>
              <p>
                Import your existing encrypted vault, SKUs, activity log, and attachments into v4.
              </p>
            </div>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => {
                setError('');
                setIsMigratingLegacy(true);
              }}
            >
              Migrate Legacy Vault
            </button>
          </div>
        )}

        {error && (
          <div className="vault-error-banner" role="alert">
            <AlertCircle size={16} />
            <span>{error}</span>
          </div>
        )}

        {capsLockActive && (
          <div className="vault-capslock-banner">
            <AlertTriangle size={14} />
            <span>Caps Lock is active</span>
          </div>
        )}

        {!isSetup && isMigratingLegacy ? (
          <form onSubmit={handleMigrateLegacy} className="vault-login-form">
            <div className="form-group">
              <label>
                {legacyUseRecovery ? 'Legacy Recovery Code' : 'Current Legacy Vault Password'}
              </label>
              <input
                type={legacyUseRecovery ? 'text' : 'password'}
                className="form-input"
                value={legacySecret}
                onChange={(e) => setLegacySecret(e.target.value)}
                onKeyUp={handleKeyEvent}
                placeholder={
                  legacyUseRecovery ? '64-character legacy recovery code' : 'Legacy password'
                }
                required
                autoFocus
              />
            </div>

            <label className="form-checkbox-row">
              <input
                type="checkbox"
                checked={legacyUseRecovery}
                onChange={(e) => setLegacyUseRecovery(e.target.checked)}
              />
              <span>Unlock legacy vault with recovery code instead</span>
            </label>

            <div className="form-group">
              <label>New v4 Master Password (min. 8 characters)</label>
              <div className="vault-input-wrap">
                <input
                  type={showPassword ? 'text' : 'password'}
                  className="form-input"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  onKeyUp={handleKeyEvent}
                  placeholder="Choose a strong password"
                  required
                />
                <button
                  type="button"
                  className="btn-icon vault-eye-btn"
                  onClick={() => setShowPassword(!showPassword)}
                  aria-label="Toggle password visibility"
                >
                  {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            <div className="form-group">
              <label>Confirm New Master Password</label>
              <input
                type={showConfirmPassword ? 'text' : 'password'}
                className="form-input"
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                onKeyUp={handleKeyEvent}
                placeholder="Re-enter password"
                required
              />
            </div>

            <button type="submit" className="btn-primary vault-submit-btn" disabled={isSubmitting}>
              <Lock size={16} />
              <span>{isSubmitting ? 'Migrating Vault...' : 'Migrate & Upgrade to v4'}</span>
            </button>

            <button
              type="button"
              className="btn-secondary vault-submit-btn"
              onClick={() => {
                setIsMigratingLegacy(false);
                setError('');
              }}
            >
              Back to New Vault Setup
            </button>
          </form>
        ) : !isSetup ? (
          <form onSubmit={handleSetup} className="vault-login-form">
            <div className="form-group">
              <label>Master Password</label>
              <div className="vault-input-wrap">
                <input
                  type={showPassword ? 'text' : 'password'}
                  className="form-input"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  onKeyUp={handleKeyEvent}
                  placeholder="Minimum 8 characters"
                  required
                  autoFocus
                />
                <button
                  type="button"
                  className="btn-icon vault-eye-btn"
                  onClick={() => setShowPassword(!showPassword)}
                  aria-label="Toggle password visibility"
                >
                  {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            <div className="form-group">
              <label>Confirm Master Password</label>
              <div className="vault-input-wrap">
                <input
                  type={showConfirmPassword ? 'text' : 'password'}
                  className="form-input"
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                  onKeyUp={handleKeyEvent}
                  placeholder="Confirm master password"
                  required
                />
                <button
                  type="button"
                  className="btn-icon vault-eye-btn"
                  onClick={() => setShowConfirmPassword(!showConfirmPassword)}
                  aria-label="Toggle confirm password visibility"
                >
                  {showConfirmPassword ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </div>

            <button type="submit" className="btn-primary vault-submit-btn" disabled={isSubmitting}>
              <Lock size={16} />
              <span>{isSubmitting ? 'Creating Vault...' : 'Create Encrypted Vault'}</span>
            </button>
          </form>
        ) : (
          <form onSubmit={handleLogin} className="vault-login-form">
            <div className="form-group">
              <label>{useRecovery ? 'Recovery Key' : 'Master Password'}</label>
              <div className="vault-input-wrap">
                <input
                  type={showPassword || useRecovery ? 'text' : 'password'}
                  className="form-input"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  onKeyUp={handleKeyEvent}
                  placeholder={useRecovery ? '64-character hex recovery key' : 'Enter master password'}
                  required
                  autoFocus
                />
                {!useRecovery && (
                  <button
                    type="button"
                    className="btn-icon vault-eye-btn"
                    onClick={() => setShowPassword(!showPassword)}
                    aria-label="Toggle password visibility"
                  >
                    {showPassword ? <EyeOff size={16} /> : <Eye size={16} />}
                  </button>
                )}
              </div>
            </div>

            <button type="submit" className="btn-primary vault-submit-btn" disabled={isSubmitting}>
              <Lock size={16} />
              <span>{isSubmitting ? 'Unlocking...' : 'Unlock Vault'}</span>
            </button>

            <div className="vault-login-links">
              <button
                type="button"
                className="vault-link-btn"
                onClick={() => {
                  setUseRecovery(!useRecovery);
                  setPassword('');
                  setError('');
                }}
              >
                <KeyRound size={14} />
                <span>{useRecovery ? 'Use Master Password' : 'Unlock with Recovery Key'}</span>
              </button>
            </div>
          </form>
        )}

        <div className="vault-login-footer">
          <button type="button" className="vault-link-btn" onClick={handleRestoreDatabase}>
            <UploadCloud size={14} />
            <span>Restore Encrypted Backup (.enc / .zip)</span>
          </button>
        </div>
      </div>
    </div>
  );
};
