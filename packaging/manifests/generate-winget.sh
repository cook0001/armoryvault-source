#!/usr/bin/env bash
set -euo pipefail

# generate-winget.sh
# Generates Microsoft WinGet YAML manifests for ArmoryVault release.

VERSION="${1:-3.1.3}"
INSTALLER_URL="${2:-https://github.com/cook0001/armoryvault-source/releases/download/v${VERSION}/ArmoryVault_${VERSION}_x64-setup.exe}"
SHA256="${3:-}"
OUTPUT_DIR="${4:-packaging/manifests/winget}"

mkdir -p "$OUTPUT_DIR"

# Version manifest
cat << EOF > "$OUTPUT_DIR/com.armoryvault.desktop.yaml"
# Created with ArmoryVault on-demand release automation
PackageIdentifier: com.armoryvault.desktop
PackageVersion: ${VERSION}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
EOF

# Installer manifest
cat << EOF > "$OUTPUT_DIR/com.armoryvault.desktop.installer.yaml"
# Created with ArmoryVault on-demand release automation
PackageIdentifier: com.armoryvault.desktop
PackageVersion: ${VERSION}
Platform:
  - Windows.Desktop
MinimumOSVersion: 10.0.17763.0
InstallerType: nullsoft
InstallModes:
  - interactive
  - silent
Installers:
  - Architecture: x64
    InstallerUrl: ${INSTALLER_URL}
    InstallerSha256: ${SHA256:-PENDING_SHA256}
    InstallerType: nullsoft
ManifestType: installer
ManifestVersion: 1.6.0
EOF

# Locale manifest
cat << EOF > "$OUTPUT_DIR/com.armoryvault.desktop.locale.en-US.yaml"
# Created with ArmoryVault on-demand release automation
PackageIdentifier: com.armoryvault.desktop
PackageVersion: ${VERSION}
PackageLocale: en-US
Publisher: Daniel Cook
PublisherUrl: https://armstrader.store
PrivacyUrl: https://armstrader.store/privacy
PackageName: ArmoryVault
PackageUrl: https://armstrader.store
License: Proprietary
Copyright: Copyright (c) Daniel Cook. All rights reserved.
ShortDescription: Privacy-first firearm inventory, reloading ledger, and offline ballistics suite.
Description: |
  ArmoryVault is a local-first application designed for secure firearm inventory tracking,
  reloading component management, and high-precision exterior ballistics computation.
Tags:
  - inventory
  - firearms
  - reloading
  - ballistics
  - firearms-management
ManifestType: defaultLocale
ManifestVersion: 1.6.0
EOF

echo "WinGet manifests successfully generated in: $OUTPUT_DIR"
