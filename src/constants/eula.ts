export interface LicenseSection {
  title: string;
  content: string;
}

export const LICENSE_METADATA = {
  appName: 'ArmoryVault',
  licenseName: 'BSD-3-Clause',
  copyright: 'Copyright (c) 2026 Daniel Cook (cook0001).',
  summary:
    'ArmoryVault is open-source desktop software licensed under the BSD 3-Clause License. Your vault and attachments are encrypted locally on your device.',
};

export const LICENSE_SECTIONS: LicenseSection[] = [
  {
    title: 'BSD 3-Clause License',
    content: `Copyright (c) 2026 Daniel Cook (cook0001). All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`,
  },
  {
    title: 'Firearms, Reloading & Legal Compliance Notice',
    content:
      'ArmoryVault is a personal recordkeeping tool and does not constitute legal advice or a certified reloading manual. Always verify reloading component data against published manufacturer manuals and comply with all applicable federal, state, and local laws.',
  },
  {
    title: 'Local Privacy & Optional Network Features',
    content:
      'Vault inventory, notes, photos, and documents are stored locally and encrypted with Argon2id and AES-256-GCM. No analytics or telemetry are sent. Outbound network connections occur only when you explicitly check for software updates via GitHub Releases or run a manual UPC barcode lookup.',
  },
];

// Kept for backward import compatibility within tests/settings.
export const EULA_METADATA = {
  appName: LICENSE_METADATA.appName,
  edition: 'Desktop Edition',
  licenseModel: LICENSE_METADATA.licenseName,
  copyright: LICENSE_METADATA.copyright,
  summary: LICENSE_METADATA.summary,
};

export const EULA_SECTIONS = LICENSE_SECTIONS;
