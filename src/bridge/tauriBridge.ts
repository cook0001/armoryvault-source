import { invoke, isTauri } from '@tauri-apps/api/core';
import { platform as getOsPlatform } from '@tauri-apps/plugin-os';
import { relaunch } from '@tauri-apps/plugin-process';
import type {
  Accessory,
  ActivityLogEntry,
  Ammo,
  CustomSchedulePreset,
  CustomSkuDatabase,
  Firearm,
  HandloadDeductions,
  ReloadingComponent,
  StorageLocation,
} from '../types';

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

/**
 * Attaches the native Tauri IPC bridge to `window.api`.
 * Never falls back silently to unencrypted browser storage in Tauri runtime.
 */
export async function setupDesktopBridge(): Promise<void> {
  if (typeof window === 'undefined' || window.api) {
    return;
  }

  if (!isTauri()) {
    console.warn('[TauriBridge] Running outside Tauri desktop runtime; native vault commands unavailable.');
    return;
  }

  window.api = {
    getPlatform: () => {
      try {
        const os = getOsPlatform();
        return os === 'macos' ? 'darwin' : os === 'windows' ? 'win32' : 'linux';
      } catch {
        return 'darwin';
      }
    },

    restartApp: () => {
      void relaunch();
    },

    // Vault & Authentication (v4 Argon2id + AES-256-GCM)
    isVaultSetup: () => invoke<boolean>('is_vault_setup'),
    hasLegacyVault: () => invoke<boolean>('has_legacy_vault'),
    isVaultLocked: () => invoke<boolean>('is_vault_locked'),
    setupVault: (password: string) => invoke<string>('setup_vault', { password }),
    migrateLegacyVault: (legacySecret: string, useRecoveryCode: boolean, newPassword: string) =>
      invoke<string>('migrate_legacy_vault', { legacySecret, useRecoveryCode, newPassword }),
    importLegacyVaultFile: (filePath: string, legacySecret: string, useRecoveryCode: boolean) =>
      invoke<{ success: boolean; message?: string; error?: string }>('import_legacy_vault_file', {
        filePath,
        legacySecret,
        useRecoveryCode,
      }),
    unlockVault: async (password: string) => {
      try {
        return await invoke<boolean>('unlock_vault', { password });
      } catch {
        return false;
      }
    },
    unlockWithRecoveryCode: async (code: string) => {
      try {
        return await invoke<boolean>('unlock_with_recovery_code', { code });
      } catch {
        return false;
      }
    },
    lockVault: () => invoke<void>('lock_vault'),
    getRecoveryCode: () => invoke<string | null>('get_recovery_code'),
    changePassword: async (
      currentPassword: string,
      newPassword: string,
      regenerateRecoveryKey?: boolean
    ) => {
      try {
        return await invoke<{ success: boolean; newRecoveryCode?: string | null; error?: string }>(
          'change_password',
          {
            currentPassword,
            newPassword,
            regenerateRecoveryKey: Boolean(regenerateRecoveryKey),
          }
        );
      } catch (err: any) {
        return { success: false, error: typeof err === 'string' ? err : err?.message || 'Failed to change password' };
      }
    },
    regenerateRecoveryKey: async (currentPassword: string) => {
      try {
        return await invoke<{ success: boolean; newRecoveryCode?: string | null; error?: string }>(
          'regenerate_recovery_key',
          { currentPassword }
        );
      } catch (err: any) {
        return { success: false, error: typeof err === 'string' ? err : err?.message || 'Failed to regenerate recovery key' };
      }
    },

    // Firearms CRUD
    getFirearms: () => invoke<Firearm[]>('get_firearms'),
    addFirearm: (firearm: Firearm) => invoke<number>('add_firearm', { firearm }),
    updateFirearm: (id: number, firearm: Firearm) => invoke<number>('update_firearm', { id, firearm }),
    deleteFirearm: (id: number) => invoke<number>('delete_firearm', { id }),

    // Ammunition CRUD
    getAmmo: () => invoke<Ammo[]>('get_ammo'),
    addAmmo: (ammo: Ammo) => invoke<number>('add_ammo', { ammo }),
    updateAmmo: (id: number, ammo: Ammo) => invoke<number>('update_ammo', { id, ammo }),
    deleteAmmo: (id: number) => invoke<number>('delete_ammo', { id }),

    // Accessories CRUD
    getAccessories: () => invoke<Accessory[]>('get_accessories'),
    addAccessory: (accessory: Accessory) => invoke<number>('add_accessory', { accessory }),
    updateAccessory: (id: number, accessory: Accessory) =>
      invoke<number>('update_accessory', { id, accessory }),
    deleteAccessory: (id: number) => invoke<number>('delete_accessory', { id }),

    // Reloading Components & Handload Batch Manufacturing
    getComponents: () => invoke<ReloadingComponent[]>('get_components'),
    addComponent: (component: ReloadingComponent) => invoke<number>('add_component', { component }),
    updateComponent: (id: number, component: ReloadingComponent) =>
      invoke<number>('update_component', { id, component }),
    deleteComponent: (id: number) => invoke<number>('delete_component', { id }),
    manufactureHandloadBatch: (ammoId: number, quantity: number, deductions: HandloadDeductions) =>
      invoke<{ success: boolean; newAmmoCount?: number; error?: string }>(
        'manufacture_handload_batch',
        { ammoId, quantity, deductions }
      ),

    // Custom SKUs Catalog
    getSkus: () => invoke<CustomSkuDatabase>('get_skus'),
    saveSkus: async (skus: CustomSkuDatabase) => {
      await invoke<boolean>('save_skus', { skus });
      return true;
    },
    deleteSku: async (skuId: string) => {
      await invoke<string>('delete_sku', { skuId });
      return true;
    },
    exportSkusCatalog: () => invoke<any>('export_skus_catalog'),
    importSkusCatalog: (catalogData: any, mode?: 'merge' | 'overwrite') =>
      invoke<any>('import_skus_catalog', {
        catalogData,
        mode: mode === 'overwrite' ? 'replace' : 'merge',
      }),

    // Storage Locations
    getStorageLocations: () => invoke<StorageLocation[]>('get_storage_locations'),
    addStorageLocation: async (location: StorageLocation) => {
      const saved = await invoke<any>('add_storage_location', { location });
      return Number(saved?.id) || Date.now();
    },
    updateStorageLocation: async (id: number | string, location: StorageLocation) => {
      await invoke<any>('update_storage_location', { id: String(id), location });
      return Number(id) || 1;
    },
    deleteStorageLocation: async (id: number | string) => {
      await invoke<string>('delete_storage_location', { id: String(id) });
      return Number(id) || 1;
    },

    // Activity Log
    getActivityLog: () => invoke<ActivityLogEntry[]>('get_activity_log'),

    // Maintenance & Range Sessions
    completeMaintenanceTask: (firearmId, taskId, logData) =>
      invoke<boolean>('complete_maintenance_task', { firearmId, taskId, logData }),
    logRangeSession: (sessionData) =>
      invoke<{ success: boolean; firearm_rounds?: number; ammo_remaining?: number; error?: string }>(
        'log_range_session',
        { sessionData }
      ),
    getCustomSchedulePresets: () => invoke<CustomSchedulePreset[]>('get_custom_schedule_presets'),
    saveCustomSchedulePresets: (presets: CustomSchedulePreset[]) =>
      invoke<boolean>('save_custom_schedule_presets', { presets }),

    // Batch CSV Imports
    importFirearmsBatch: (firearmsList: Firearm[], updatesList?: any[]) =>
      invoke<any>('import_firearms_batch', { firearmsList, updatesList }),
    importAmmoBatch: (ammoList: Ammo[], updatesList?: any[]) =>
      invoke<any>('import_ammo_batch', { ammoList, updatesList }),
    importAccessoriesBatch: (accessoriesList: Accessory[]) =>
      invoke<any>('import_accessories_batch', { accessoriesList }),
    importComponentsBatch: (componentsList: ReloadingComponent[]) =>
      invoke<any>('import_components_batch', { componentsList }),

    // Config & Preferences
    getConfig: (key: string) => invoke<any>('get_config', { key }),
    setConfig: async (key: string, value: any) => {
      await invoke<boolean>('set_config', { key, value });
    },

    // Media, Documents & Files (Encrypted at rest)
    saveBase64Photo: (base64Data: string, filename: string) =>
      invoke<string>('save_base64_photo', { base64Data, filename }),
    saveBase64Document: (base64Data: string, filename: string) =>
      invoke<string>('save_base64_document', { base64Data, filename }),
    selectAndSavePhoto: () => invoke<string[] | null>('select_and_save_photo'),
    selectAndSaveDocument: () => invoke<{ name: string; path: string } | null>('select_and_save_document'),
    selectCSVFile: () => invoke<{ name: string; path: string; content: string } | null>('select_csv_file'),
    exportData: (content: string, defaultName: string) =>
      invoke<string | null>('save_text_file', { content, defaultName }),
    openExternalFile: (filePath: string) => invoke<void>('open_external_file', { filePath }),
    openUrl: (url: string) => invoke<void>('open_url', { url }),
    readFileBase64: (filePath: string) => invoke<string | null>('read_file_base64', { filePath }),
    readFileBuffer: async (filePath: string) => {
      const arr = await invoke<number[] | null>('read_file_buffer', { filePath });
      return arr ? new Uint8Array(arr) : null;
    },
    saveQRImage: ({ itemName, qrDataUrl }) =>
      invoke<boolean>('save_qr_image', { itemName, qrDataUrl }),

    // Explicit User-Triggered UPC Lookup
    lookupUPC: (upc: string) => invoke<any>('lookup_upc', { upc }),

    // Backups & Restore
    getBackupFolder: () => invoke<string | null>('get_backup_folder'),
    selectBackupFolder: () => invoke<string | null>('select_backup_folder'),
    createZipBackup: () => invoke<any>('create_zip_backup'),
    restoreBackup: () => invoke<any>('restore_backup'),
    importDatabase: () => invoke<any>('import_database'),

    // Native In-Process Rust PDF Reports
    generateWorkOrder: (data: any) => invoke<string | null>('generate_work_order', { data }),
    generateArmoryBinder: (data: any) => invoke<string | null>('generate_armory_binder', { data }),
    generateBillOfSale: (data: any) => invoke<string | null>('generate_bill_of_sale', { data }),
    generateInsuranceReport: (data: any) => invoke<string | null>('generate_insurance_report', { data }),

    // QR Label Printing
    printQRLabel: async ({ itemName, itemDetails, qrDataUrl }) => {
      const printWindow = window.open('', '_blank', 'width=650,height=650');
      if (!printWindow) return false;
      const safeTitle = escapeHtml(itemName);
      const safeDetails = escapeHtml(itemDetails);
      const safeSrc = qrDataUrl.startsWith('data:image/') ? qrDataUrl : '';
      const html = `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <title>QR Label - ${safeTitle}</title>
  <style>
    @page { size: auto; margin: 10mm; }
    body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 20px; text-align: center; color: #000; }
    .label-card { border: 1.5px solid #000; border-radius: 6px; padding: 16px; max-width: 320px; }
    .title { font-size: 15pt; font-weight: 700; margin-bottom: 6px; }
    .details { font-size: 10pt; color: #333; margin-bottom: 12px; white-space: pre-line; }
    .qr-img { width: 180px; height: 180px; }
  </style>
</head>
<body>
  <div class="label-card">
    <div class="title">${safeTitle}</div>
    <div class="details">${safeDetails}</div>
    <img class="qr-img" src="${safeSrc}" alt="QR Code" />
  </div>
</body>
</html>`;
      printWindow.document.write(html);
      printWindow.document.close();
      const triggerPrint = () => {
        printWindow.focus();
        printWindow.onafterprint = () => {
          printWindow.close();
        };
        printWindow.print();
      };
      const img = printWindow.document.querySelector('img');
      if (img && !img.complete) {
        img.onload = () => setTimeout(triggerPrint, 50);
        img.onerror = () => setTimeout(triggerPrint, 50);
      } else {
        setTimeout(triggerPrint, 100);
      }
      return true;
    },
  };
}
