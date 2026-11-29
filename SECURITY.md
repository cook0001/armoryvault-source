# Security Policy

## Supported Versions

| Version | Supported | Notes |
| :--- | :--- | :--- |
| 4.x | Yes | Active Tauri v2 release line |
| < 4.0.0 | No | Legacy releases (one-way vault migration to v4 supported) |

## Reporting a Vulnerability

If you find a cryptographic flaw, path confinement bypass, memory-handling bug, or other security issue in ArmoryVault, report it privately rather than opening a public issue.

1. Open the Security tab of `cook0001/armoryvault-source` on GitHub and click **Report a vulnerability** to start a private security advisory.
2. Do not attach real serial numbers, personal identifying details, or real vault files/keys.
3. Include the affected OS, ArmoryVault version, and minimal reproduction steps.

Target response times are 48 hours for initial acknowledgment and 5 business days for triage.

## Security Architecture

- Vault encryption: `armoryvault.v4.enc` uses Argon2id (64 MiB, 3 iterations, parallelism 1) to derive a wrapping key for a random 256-bit AES-256-GCM master key, with a separate wrapped recovery key.
- In-memory working store: While unlocked, records reside in an in-memory SQLite database (`rusqlite`) and are serialized and atomically re-encrypted to disk on mutation. Locking or closing the app drops the in-memory connection and clears key material using `zeroize`.
- Encrypted attachments: Photos, thumbnails, and documents are stored encrypted on disk (`.avenc`). The custom `local-file://` protocol enforces vault unlock state, canonical path confinement to the app's `photos/` and `documents/` directories, and `Cache-Control: private, no-store`.
- External file viewing: Opening an attached document with the OS viewer decrypts a copy into a dedicated `.temp_view/` staging directory that is wiped on lock, startup, and exit.
- Offline operation: There is no background sync daemon, LAN listener, cloud database, or telemetry. Outbound HTTPS calls occur only when the user manually checks GitHub Releases for updates or triggers a UPC barcode lookup.
