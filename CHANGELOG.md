# Changelog

## [4.0.4] - 2026-12-18

### Changed
- Route updater endpoint checks through `updates.patchcraft.dev` with GitHub fallback (`src-tauri/tauri.conf.json`).

## [4.0.3] - 2026-12-18

### Changed
- Updated Rust and frontend dependencies (`rusqlite` 0.44.0, `rfd` 0.18.0, `@tauri-apps/plugin-dialog` 2.9.0, `zustand` 5.1.0, `react-router-dom` 7.18.7, `lucide-react` 1.90.0, `vite` 8.4.2, and test/security lockfile refreshes).
- Fixed release finalization to include `.rpm` packages and locally signed macOS builds in `SHA256SUMS.txt` and to sign uploaded macOS `.app.tar.gz` bundles into `latest.json`.

## [4.0.2] - 2026-12-02

### Security & Vault Hardening
- Prevented `setup_vault` from overwriting an existing vault file, validated Argon2id KDF parameters, cleared split lock states on failed unlocks, and rejected password or recovery key changes while locked.
- Enforced strict extension allowlists for saved photos, documents, and external file opens, normalized `local-file://` and `http://local-file.localhost/` paths, removed unused `save_photo`/`save_document` IPC commands, tightened dev CSP, and scoped `.temp_view` cleanup to the main window.
- Hardened ZIP backup restores with RAII staging cleanup, entry/byte caps, and non-destructive JSON merge imports with fresh ID, accessory mount, and storage location remapping.

### Bug Fixes & UI
- Removed optional sidebar section-visibility toggles and dead legacy companion/module CSS rules.
- Fixed store refresh race conditions and cleared cached store state on vault lock, and synced React page state consistently across inventory views and modals.
- Applied Privacy Mode masking across Bound Book, NFA Tracker, Ammo, Reloading Components, Storage badges, Firearm Details, and Maintenance views.
- Fixed CSV mid-field quote parsing, formatted-number comma handling, duplicate firearm field preservation, duplicate ammo accumulation with grain/type deduping, local date standardization, Live Preview columns, revolver/shotgun caliber profile detection, immutable accessory mount allocation/transfer, Light Mode surface/dropdown contrast, `Escape` key closing, Command Palette styles, and Batch Label Studio QR rendering/print layout.

### Reliability & Tests
- Wrapped multi-step range session, handload batch, and batch import database mutations in transactions, preserved baseline `round_count`, handled `legacy_*` maintenance completions, and made PDF serial masking UTF-8 safe.
- Expanded Rust unit tests and Vitest regression suites across vault crypto, media allowlists, importers, CSV transformers, utilities, and modals.

## [4.0.1] - 2026-11-29

### Bug Fixes
- Fixed the recovery key display on the vault setup screen overflowing past the reveal button and card container, and added a Copy action alongside Reveal.
- Fixed false `C&R` tagging on modern firearms graded with `NRA` condition labels by matching vintage/C&R classification strictly against `firearm_type`.
- Fixed invisible dark-on-dark `<h1>` headings across pages and resolved Light Mode contrast, hardcoded dark modal surfaces, and modal opacity bleed-through across Settings, Storage Detail, Storage QR, Activity Log, SKU Manager, Recovery Key, Change Password, Label Studio, Bound Book, NFA Tracker, and Firearm Details.
- Fixed `log_range_session` to read numeric ammunition grain weights when recording `ammo_used` and keep `firearm.round_count` synchronized with logged range trips.
- Fixed `FirearmForm` photo previews to resolve paths through `getLocalImageUrl()`, pinned form footers outside scrolling modal bodies (`AmmoModal`, `AccessoryModal`, `ReloadingComponentModal`), added `Escape` close handling on modals, and fixed storage `+N more` counts and singular/plural labels.

### Print & PDF Exports
- Added native JPEG photo embedding (decrypting `.avenc` media strictly in memory) to Insurance Appraisal Binder, Armorer Work Order, and Bill of Sale PDFs, including a 2-column Photographic Asset Schedule in the Insurance Appraisal Binder.
- Fixed accessory (`manufacturer`/`model`/`serialNumber`) and ammunition (`manufacturer`/`projectile`/`type`) field mappings in Insurance Appraisal PDF generation, included NFA accessories alongside NFA firearms, prevented orphaned PDF section headings, and resolved Work Order header title/metadata overlap.
- Fixed Batch Label Studio printing a blank page (`no-print` previously wrapped `.printable-sheet-area`), replaced placeholder QR SVGs with real `qrcode` codes, fixed ammo label field mapping, and added multi-sheet print support.
- Added firearm photo display and multi-page `@media print` support to the Gunsmith Dossier, added `@media print` isolation to `AmmoCanLabelModal`, and enabled `.print-header` visibility when printing Bound Book and NFA Tracker views.

## [4.0.0] - 2026-11-28

### Scope & Architecture
- Consolidated ArmoryVault into a focused offline inventory and compliance vault covering firearms, ammunition, reloading components, accessories/optics, storage locations, maintenance, ATF Bound Book, NFA tracking, batch labels, SKU catalog, CSV/DB import-export, backups, and native PDF reports.
- Removed out-of-scope modules and subsystems: ballistics calculator, load development bench, standalone OpticsVault, remote FFL/Range pickers, fake Module Center / remote module downloads, plaintext `module_data/*.sqlite` layer, and the dual-port LAN/BLE Companion sync subsystem (`axum`, `tokio`, `btleplug`, `local-ip-address`).
- Replaced module downloads with built-in Settings toggles controlling sidebar visibility for optional sections (Reloading, Maintenance, ATF Bound Book, NFA Tracker, Label Studio).
- Removed external web font loads (`fonts.googleapis.com`) and removed the silent `mockBackend` `localStorage` fallback from `src/bridge/tauriBridge.ts`.

### Security & Vault v4
- Introduced the `armoryvault.v4.enc` vault format using Argon2id (64 MiB, 3 iterations) key derivation, AES-256-GCM authenticated encryption, envelope-wrapped master key with separate recovery key, atomic temp-and-rename persistence, and `zeroize` key clearing on lock/drop.
- Added one-way migration and import for legacy v2/v3 `.enc` vaults from the unlock screen and Settings.
- Encrypted stored photos, thumbnails, and documents at rest (`.avenc`), confined the `local-file://` protocol and file-reading commands strictly to app media directories while unlocked, removed wildcard CORS headers, and added `.temp_view/` cleanup on startup, lock, and exit.
- Hardened `open_url` to validate `http://`/`https://` URLs via `tauri-plugin-opener`, added filename traversal sanitization for saved media, tightened Tauri CSP, and removed unused `tauri-plugin-fs` capability permissions.

### Reports & Exports
- Replaced external `typst` CLI probing, `.typ` templates, HTML-in-`.pdf` fallbacks, and remote ArmsTrader cloud PDF rendering with a pure in-process Rust PDF generator (`pdf-writer`) covering armory insurance reports, bills of sale, and maintenance work orders.
- Added native `save_text_file` support and XSS-safe HTML escaping for printable QR labels.

### Bug Fixes
- Fixed `restore_backup` mutex deadlock where `flush_vault()` attempted to re-lock `state.db`, and staged ZIP extraction before modifying active vault state.
- Fixed `manufacture_handload_batch` payload mismatch (`powderAmountGrains`, `quantity`, and powder `lbs`/`oz`/`grains` conversion).
- Fixed `set_config` and `save_custom_schedule_presets` failing to flush changes to the encrypted vault file.
- Aligned `change_password` and `regenerate_recovery_key` response payloads with frontend expectations (`{ success, newRecoveryCode }`).

### UI & Branding
- Flattened desktop styling to solid dark/light surfaces with a single steel-blue accent (`#3b6ea5`), removing glassmorphism blurs, glow shadows, ambient mesh/grid backgrounds, tactical theme variants, and micro-widget toggles while retaining theme mode, density, sidebar visibility, and Privacy Mode.
- Replaced the legacy app icon with a geometric vector SVG (`app-icon.svg`) regenerated across all desktop icon sizes.

### License & Distribution
- Relicensed ArmoryVault from proprietary EULA to BSD-3-Clause.
- Removed supplemental packaging scripts (`packaging/`, `package-on-demand.yml`), static `website/`, and legacy docs to focus distribution on native Tauri installers via GitHub Releases.
