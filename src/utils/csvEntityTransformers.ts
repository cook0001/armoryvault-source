import type { Accessory, Ammo, Firearm, ReloadingComponent } from "../types";
import { parseCurrency, parseCurrencyOrNull } from "./currency";
import {
  type ColumnMapping,
  standardizeCondition,
  standardizeDate,
  type TransformationResult,
} from "./csvImport";

/**
 * Transforms raw CSV rows into typed Firearm objects based on column mappings.
 */
export const transformFirearmsRows = (
  rawRows: Record<string, string>[],
  mappings: ColumnMapping[]
): TransformationResult<Firearm> => {
  const valid: Firearm[] = [];
  const warnings: { row: number; item: Partial<Firearm>; message: string }[] = [];
  const errors: { row: number; raw: Record<string, string>; message: string }[] = [];

  const mapLookup = new Map<string, string>();
  mappings.forEach((m) => {
    if (m.targetField) mapLookup.set(m.csvHeader, m.targetField);
  });

  rawRows.forEach((row, index) => {
    const rowNum = index + 1;
    const item: any = {};

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      item[target] = val.trim();
    }

    // Required check: Make or Model must exist
    if (!item.make && !item.model) {
      errors.push({
        row: rowNum,
        raw: row,
        message: 'Missing both Make/Manufacturer and Model.',
      });
      return;
    }

    const firearm: Partial<Firearm> = {
      make: item.make || 'Unknown Make',
      model: item.model || 'Unknown Model',
      serial_number: item.serial_number || '',
      caliber: item.caliber || '',
      firearm_type: item.firearm_type || 'Other',
      action_type: item.action_type || '',
      barrel_length: item.barrel_length || '',
      finish: item.finish || '',
      condition: item.condition ? standardizeCondition(item.condition) : 'Good',
      purchase_date: item.purchase_date ? standardizeDate(item.purchase_date) : '',
      purchase_price: item.purchase_price ? parseCurrencyOrNull(item.purchase_price) : null,
      purchased_from: item.purchased_from || '',
      notes: item.notes || '',
      round_count: item.round_count ? parseInt(item.round_count, 10) || 0 : 0,
      is_sold:
        item.is_sold === true ||
        ['sold', 'yes', 'true', 'disposed', '1'].includes(
          String(item.is_sold || '')
            .toLowerCase()
            .trim()
        ) ||
        Boolean(
          item.sold_date ||
            item.sold_to_name ||
            (item.sold_price !== undefined &&
              item.sold_price !== null &&
              String(item.sold_price).trim() !== '')
        ),
      sold_date: item.sold_date ? standardizeDate(item.sold_date) : '',
      sold_price: item.sold_price ? parseCurrencyOrNull(item.sold_price) : null,
      sold_to_name: item.sold_to_name || '',
      is_nfa:
        item.is_nfa === true ||
        ['yes', 'true', '1'].includes(String(item.is_nfa).toLowerCase().trim()),
      nfa_type: item.nfa_type || undefined,
    };

    if (!firearm.serial_number) {
      warnings.push({
        row: rowNum,
        item: firearm,
        message: 'No serial number provided; record will not be deduplicated.',
      });
    }

    valid.push(firearm as Firearm);
  });

  return { valid, warnings, errors };
};

/**
 * Transforms raw CSV rows into typed Ammo objects based on column mappings.
 */
export const transformAmmoRows = (
  rawRows: Record<string, string>[],
  mappings: ColumnMapping[]
): TransformationResult<Ammo> => {
  const valid: Ammo[] = [];
  const warnings: { row: number; item: Partial<Ammo>; message: string }[] = [];
  const errors: { row: number; raw: Record<string, string>; message: string }[] = [];

  const mapLookup = new Map<string, string>();
  mappings.forEach((m) => {
    if (m.targetField) mapLookup.set(m.csvHeader, m.targetField);
  });

  rawRows.forEach((row, index) => {
    const rowNum = index + 1;
    const item: any = {};

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      item[target] = val.trim();
    }

    if (!item.caliber && !item.manufacturer && !item.name) {
      errors.push({
        row: rowNum,
        raw: row,
        message: 'Missing Caliber, Manufacturer, and Product Name.',
      });
      return;
    }

    const qty = item.quantity ? parseInt(item.quantity.replace(/[^0-9]/g, ''), 10) || 0 : 0;
    const boxPrice = item.box_price ? parseCurrency(item.box_price) : 0;
    const rpb = item.rounds_per_box ? parseInt(item.rounds_per_box, 10) || 0 : 0;
    const cpr = item.cost_per_round
      ? parseCurrency(item.cost_per_round)
      : rpb > 0 && boxPrice > 0
        ? boxPrice / rpb
        : 0;

    const ammo: Partial<Ammo> = {
      caliber: item.caliber || 'Unknown Caliber',
      manufacturer: item.manufacturer || 'Generic',
      type: item.type === 'handload' || item.powder || item.powderCharge ? 'handload' : 'factory',
      count: qty,
      grain:
        item.grain_weight || item.grain
          ? parseInt(item.grain_weight || item.grain, 10) || 0
          : undefined,
      projectile: item.bullet_type || item.projectile || 'FMJ',
      bullet_manufacturer: item.bullet_manufacturer || undefined,
      powder: item.powder || undefined,
      powderCharge: item.powderCharge ? parseFloat(item.powderCharge) || undefined : undefined,
      primer: item.primer || undefined,
      primer_type: item.primer_type || undefined,
      brass: item.brass || undefined,
      oal: item.oal ? parseFloat(item.oal) || undefined : undefined,
      costPerRound: cpr > 0 ? cpr : undefined,
      notes: item.notes || '',
    };

    valid.push(ammo as Ammo);
  });

  return { valid, warnings, errors };
};

/**
 * Transforms raw CSV rows into typed ReloadingComponent objects.
 */
export const transformComponentRows = (
  rawRows: Record<string, string>[],
  mappings: ColumnMapping[]
): TransformationResult<ReloadingComponent> => {
  const valid: ReloadingComponent[] = [];
  const warnings: { row: number; item: Partial<ReloadingComponent>; message: string }[] = [];
  const errors: { row: number; raw: Record<string, string>; message: string }[] = [];

  const mapLookup = new Map<string, string>();
  mappings.forEach((m) => {
    if (m.targetField) mapLookup.set(m.csvHeader, m.targetField);
  });

  rawRows.forEach((row, index) => {
    const rowNum = index + 1;
    const item: any = {};

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      item[target] = val.trim();
    }

    let type = (item.type || 'powder').toLowerCase();
    if (type.includes('primer')) type = 'primer';
    else if (type.includes('bullet') || type.includes('projectile')) type = 'bullet';
    else if (type.includes('brass') || type.includes('case')) type = 'brass';
    else type = 'powder';

    const comp: Partial<ReloadingComponent> = {
      type: type as any,
      manufacturer: item.manufacturer || 'Unknown',
      name: item.name || item.model || 'Component',
      caliber: item.caliber || '',
      quantity: item.quantity ? parseFloat(item.quantity) || 0 : 0,
      weightUnit: (item.unit || item.weightUnit || (type === 'powder' ? 'lbs' : 'grains')) as any,
      cost: item.cost ? parseCurrency(item.cost) : 0,
      notes: item.notes || '',
    };

    valid.push(comp as ReloadingComponent);
  });

  return { valid, warnings, errors };
};

/**
 * Transforms raw CSV rows into typed Accessory objects.
 */
export const transformAccessoryRows = (
  rawRows: Record<string, string>[],
  mappings: ColumnMapping[]
): TransformationResult<Accessory> => {
  const valid: Accessory[] = [];
  const warnings: { row: number; item: Partial<Accessory>; message: string }[] = [];
  const errors: { row: number; raw: Record<string, string>; message: string }[] = [];

  const mapLookup = new Map<string, string>();
  mappings.forEach((m) => {
    if (m.targetField) mapLookup.set(m.csvHeader, m.targetField);
  });

  rawRows.forEach((row, index) => {
    const rowNum = index + 1;
    const item: any = {};

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      item[target] = val.trim();
    }

    if (!item.name && !item.model) {
      errors.push({
        row: rowNum,
        raw: row,
        message: 'Missing Accessory Name/Model.',
      });
      return;
    }

    const acc: Partial<Accessory> = {
      type: (item.type as any) || 'Other',
      manufacturer: item.manufacturer || '',
      model: item.model || item.name || 'Accessory',
      serialNumber: item.serial_number || item.serialNumber || '',
      value: item.value ? parseCurrency(item.value) : 0,
      notes: item.notes || '',
      quantity: 1,
    };

    valid.push(acc as Accessory);
  });

  return { valid, warnings, errors };
};

export interface DuplicateResolutionPlan<T> {
  toInsert: T[];
  toUpdate: { existingId: number; updatedItem: Partial<T> }[];
  skippedCount: number;
}

/**
 * Resolves duplicates for Firearms based on serial number.
 */
export const resolveFirearmsDuplicates = (
  newFirearms: Firearm[],
  existingFirearms: Firearm[],
  mode: 'skip' | 'update' | 'import_all'
): DuplicateResolutionPlan<Firearm> => {
  if (mode === 'import_all') {
    return { toInsert: newFirearms, toUpdate: [], skippedCount: 0 };
  }

  const existingBySerial = new Map<string, Firearm>();
  existingFirearms.forEach((f) => {
    if (f.serial_number && f.serial_number.trim()) {
      existingBySerial.set(f.serial_number.trim().toLowerCase(), f);
    }
  });

  const toInsert: Firearm[] = [];
  const toUpdate: { existingId: number; updatedItem: Partial<Firearm> }[] = [];
  let skippedCount = 0;

  newFirearms.forEach((item) => {
    const key = item.serial_number ? item.serial_number.trim().toLowerCase() : '';
    if (key && existingBySerial.has(key)) {
      const existing = existingBySerial.get(key)!;
      if (mode === 'skip') {
        skippedCount++;
      } else if (mode === 'update' && existing.id !== undefined) {
        toUpdate.push({
          existingId: existing.id,
          updatedItem: { ...existing, ...item, id: existing.id },
        });
      }
    } else {
      toInsert.push(item);
    }
  });

  return { toInsert, toUpdate, skippedCount };
};

/**
 * Resolves duplicates for Ammo based on caliber + manufacturer + projectile.
 */
export const resolveAmmoDuplicates = (
  newAmmo: Ammo[],
  existingAmmo: Ammo[],
  mode: 'skip' | 'update' | 'import_all'
): DuplicateResolutionPlan<Ammo> => {
  if (mode === 'import_all') {
    return { toInsert: newAmmo, toUpdate: [], skippedCount: 0 };
  }

  const existingMap = new Map<string, Ammo>();
  existingAmmo.forEach((a) => {
    const key = `${a.caliber || ''}__${a.manufacturer || ''}__${a.projectile || ''}`
      .toLowerCase()
      .trim();
    existingMap.set(key, a);
  });

  const toInsert: Ammo[] = [];
  const toUpdate: { existingId: number; updatedItem: Partial<Ammo> }[] = [];
  let skippedCount = 0;

  newAmmo.forEach((item) => {
    const key = `${item.caliber || ''}__${item.manufacturer || ''}__${item.projectile || ''}`
      .toLowerCase()
      .trim();
    if (existingMap.has(key)) {
      const existing = existingMap.get(key)!;
      if (mode === 'skip') {
        skippedCount++;
      } else if (mode === 'update' && existing.id !== undefined) {
        const addedQty = Number(item.count) || 0;
        toUpdate.push({
          existingId: existing.id,
          updatedItem: {
            ...existing,
            count: (Number(existing.count) || 0) + addedQty,
          },
        });
      }
    } else {
      toInsert.push(item);
    }
  });

  return { toInsert, toUpdate, skippedCount };
};
