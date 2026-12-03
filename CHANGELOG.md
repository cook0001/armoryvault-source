# Changelog

## [Unreleased]

- Removed optional sidebar section-visibility toggles (making Reloading, Maintenance, Bound Book, NFA Tracker, and Label Studio standard built-in views) and removed dead legacy companion/module CSS rules.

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
