#!/usr/bin/env bash
set -euo pipefail

# generate-homebrew.sh
# Generates Homebrew Cask formula for ArmoryVault release.

VERSION="${1:-3.1.3}"
SHA_INTEL="${2:-PENDING_INTEL_SHA}"
SHA_ARM="${3:-PENDING_ARM_SHA}"
OUTPUT_FILE="${4:-packaging/manifests/armoryvault.rb}"

mkdir -p "$(dirname "$OUTPUT_FILE")"

cat << EOF > "$OUTPUT_FILE"
cask "armoryvault" do
  arch arm: "aarch64", intel: "x64"

  version "${VERSION}"
  sha256 arm:   "${SHA_ARM}",
         intel: "${SHA_INTEL}"

  url "https://github.com/cook0001/armoryvault-source/releases/download/v#{version}/ArmoryVault_#{version}_#{arch}.dmg"
  name "ArmoryVault"
  desc "Local-first firearm inventory, reloading ledger, and offline ballistics suite"
  homepage "https://armstrader.store"

  livecheck do
    url "https://github.com/cook0001/armoryvault-source/releases/latest"
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :high_sierra"

  app "ArmoryVault.app"

  zap trash: [
    "~/Library/Application Support/com.armoryvault.desktop",
    "~/Library/Caches/com.armoryvault.desktop",
    "~/Library/Preferences/com.armoryvault.desktop.plist",
    "~/Library/Saved Application State/com.armoryvault.desktop.savedState",
  ]
end
EOF

echo "Homebrew Cask definition generated at: $OUTPUT_FILE"
