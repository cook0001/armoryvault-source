# ArmoryVault

ArmoryVault is a local-first desktop inventory and compliance vault for firearms, ammunition, reloading components, accessories, storage locations, maintenance logs, ATF Bound Book entries, and NFA records. It is built with Tauri v2, Rust, SQLite (in-memory while unlocked), and React + TypeScript.

Website and downloads: [2a.patchcraft.dev/#armoryvault](https://2a.patchcraft.dev/#armoryvault)

## Features

- Firearms inventory with serial tracking, acquisition/disposition records, accessories and optics mounting, photos, and document attachments
- Ammunition inventory with caliber totals, lot tracking, and range session round-count deduction
- Reloading component ledger (primers, powder, projectiles, brass) with batch handload deduction into ammunition inventory
- Storage organizer with capacity tracking and QR/barcode label printing
- Maintenance scheduler, round-count cleaning intervals, and printable work orders
- ATF Bound Book and NFA item/tax-stamp tracking
- SKU and barcode catalog, CSV import/export, database import, and rotating encrypted backups
- Native in-process PDF generation for armory insurance reports, bills of sale, and maintenance work orders
- Privacy Mode serial and value masking, dark and light themes, and comfortable/compact layout density

## Encryption and Storage Architecture

Vault data is stored on disk in a single encrypted file (`armoryvault.v4.enc`).

- Key derivation uses Argon2id (64 MiB memory, 3 iterations, parallelism 1) to wrap a random 256-bit master key.
- A separate recovery key wraps the same master key so access can be restored if the primary passphrase is forgotten.
- The encrypted payload uses AES-256-GCM and is decrypted into an in-memory SQLite database (`rusqlite`) only while the vault is unlocked.
- Master key material is cleared with `zeroize` on lock and drop.
- Attached photos, thumbnails, and documents are encrypted at rest (`.avenc`) and served inside the application only while the vault is unlocked through a directory-confined `local-file://` protocol handler.
- Existing v2/v3 `.enc` vaults can be migrated one-way into the v4 format from the unlock screen or imported from Settings.

## Network Policy

ArmoryVault runs offline with no accounts, no cloud storage, and no analytics or telemetry. Outbound HTTPS requests occur only when you trigger one of two manual actions:

- Checking for application updates via GitHub Releases (`tauri-plugin-updater`)
- Running a manual UPC barcode lookup from the inventory or SKU forms

PDF reports are rendered in-process in Rust without external CLI tools or web services.

## Local Development

### Prerequisites

- Node.js 22 LTS
- Rust stable toolchain (`rustup`)
- Platform prerequisites:
  - macOS: Xcode Command Line Tools (`xcode-select --install`)
  - Windows: Visual Studio C++ Build Tools and WebView2
  - Linux (Ubuntu/Debian):

```bash
sudo apt-get update && sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libssl-dev
```

### Build and Run

```bash
git clone https://github.com/cook0001/armoryvault-source.git
cd armoryvault-source
npm install
npm run tauri:dev
```

Build native production bundles under `src-tauri/target/release/bundle/`:

```bash
npm run tauri:build
```

### Verification and Tests

```bash
npm run qc
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

`npm run qc` runs TypeScript typechecking, the Vitest unit test suite, and the Vite production build.

## Releases

Native desktop installers are published on GitHub Releases. Windows and Linux packages are built via `.github/workflows/build-all.yml`, and macOS universal builds are codesigned and notarized locally before upload:

- macOS: universal `.dmg` (`aarch64` + `x86_64`, Developer ID signed and notarized)
- Windows: NSIS `.exe` and `.msi` (`x86_64`)
- Linux: `.AppImage` and `.deb` (`x86_64`)

Each release includes a `SHA256SUMS.txt` checksum manifest.

## Related Projects

- [PatchCraft 2A & Ballistics Suite](https://2a.patchcraft.dev/) — Documentation and release index for ArmoryVault, LoadBench, and Wildcat Studio.
- [LoadBench](https://2a.patchcraft.dev/#loadbench) ([GitHub](https://github.com/cook0001/loadbench-source)) — Desktop RK4 interior ballistics simulator and reloading workbench.
- [Wildcat Studio](https://2a.patchcraft.dev/#wildcat-studio) ([GitHub](https://github.com/cook0001/wildcat-studio)) — Desktop cartridge CAD, chamber reamer modeling, and volumetric analysis suite.

## Safety and Compliance Notice

ArmoryVault is a personal recordkeeping tool. It does not provide legal advice and is not a certified reloading manual. Always verify reloading data against published manufacturer manuals and comply with applicable federal, state, and local laws.

## Support

Optional support is welcome via [GitHub Sponsors](https://github.com/sponsors/cook0001) or [Ko-fi](https://ko-fi.com/patchcraft).

## License

Licensed under the [BSD 3-Clause License](LICENSE).
