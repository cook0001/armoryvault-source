import type { Accessory, Ammo, Firearm, ReloadingComponent } from "../types";
import { parseCurrency, parseCurrencyOrNull } from "./currency";
import {
  type ColumnMapping,
  standardizeCondition,
  standardizeDate,
  type TransformationResult,
} from "./csvImport";

const stripCommas = (val: unknown): string => String(val ?? '').replace(/,/g, '').trim();

const parseCleanInt = (val: unknown, fallback = 0): number => {
  const cleaned = stripCommas(val);
  if (!cleaned) return fallback;
  const parsed = Number.parseInt(cleaned, 10);
  return Number.isFinite(parsed) ? parsed : fallback;
};

const parseCleanFloat = (val: unknown): number | undefined => {
  const cleaned = stripCommas(val);
  if (!cleaned) return undefined;
  const parsed = Number.parseFloat(cleaned);
  return Number.isFinite(parsed) ? parsed : undefined;
};

const CANONICAL_ACCESSORY_TYPES: Accessory['type'][] = [
  'Optic',
  'Suppressor',
  'Light',
  'Magazine',
  'Holster',
  'Mount',
  'Sling',
  'Stock',
  'Chassis',
  'Belt',
  'Other',
];

const normalizeAccessoryType = (raw?: string): Accessory['type'] => {
  const clean = (raw || '').trim().toLowerCase();
  if (!clean) return 'Other';
  const exact = CANONICAL_ACCESSORY_TYPES.find((t) => t.toLowerCase() === clean);
  if (exact) return exact;
  if (clean.includes('optic') || clean.includes('scope') || clean.includes('red dot')) return 'Optic';
  if (clean.includes('suppressor') || clean.includes('silencer') || clean.includes('can')) return 'Suppressor';
  if (clean.includes('light') || clean.includes('laser')) return 'Light';
  if (clean.includes('mag')) return 'Magazine';
  if (clean.includes('holster')) return 'Holster';
  if (clean.includes('mount') || clean.includes('ring')) return 'Mount';
  if (clean.includes('sling')) return 'Sling';
  if (clean.includes('stock')) return 'Stock';
  if (clean.includes('chassis')) return 'Chassis';
  if (clean.includes('belt')) return 'Belt';
  return 'Other';
};

const mappedFirearmFields = new WeakMap<Partial<Firearm>, Set<string>>();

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
    const present = new Set<string>();

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      const trimmed = val.trim();
      item[target] = trimmed;
      if (trimmed !== '') {
        present.add(target);
      }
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

    const soldDerived = Boolean(
      item.sold_date ||
        item.sold_to_name ||
        (item.sold_price !== undefined &&
          item.sold_price !== null &&
          String(item.sold_price).trim() !== '')
    );
    if (present.has('is_sold') || soldDerived) {
      present.add('is_sold');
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
      round_count: item.round_count ? parseCleanInt(item.round_count, 0) : 0,
      is_sold:
        item.is_sold === true ||
        ['sold', 'yes', 'true', 'disposed', '1'].includes(
          String(item.is_sold || '')
            .toLowerCase()
            .trim()
        ) ||
        soldDerived,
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

    mappedFirearmFields.set(firearm, present);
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

    const rpb = item.rounds_per_box ? parseCleanInt(item.rounds_per_box, 0) : 0;
    const boxes = item.boxes ? parseCleanInt(item.boxes, 0) : 0;
    const explicitQty = item.quantity ? parseCleanInt(item.quantity, 0) : 0;
    const qty = explicitQty > 0 ? explicitQty : boxes > 0 && rpb > 0 ? boxes * rpb : 0;

    const boxPrice = item.box_price ? parseCurrency(item.box_price) : 0;
    const cpr = item.cost_per_round
      ? parseCurrency(item.cost_per_round)
      : rpb > 0 && boxPrice > 0
        ? boxPrice / rpb
        : 0;

    const normalizedRawType = String(item.type || '').toLowerCase().trim();
    const ammoType: 'factory' | 'handload' =
      normalizedRawType === 'handload' ||
      normalizedRawType === 'reload' ||
      normalizedRawType === 'custom' ||
      Boolean(item.powder || item.powderCharge)
        ? 'handload'
        : 'factory';

    const parsedGrain =
      item.grain_weight || item.grain
        ? parseCleanInt(item.grain_weight || item.grain, 0)
        : undefined;

    const ammo: Partial<Ammo> = {
      caliber: item.caliber || 'Unknown Caliber',
      manufacturer: item.manufacturer || 'Generic',
      type: ammoType,
      count: qty,
      grain: parsedGrain,
      projectile: item.bullet_type || item.projectile || 'FMJ',
      bullet_manufacturer: item.bullet_manufacturer || undefined,
      powder: item.powder || undefined,
      powderCharge: parseCleanFloat(item.powderCharge),
      primer: item.primer || undefined,
      primer_type: item.primer_type || undefined,
      brass: item.brass || undefined,
      oal: parseCleanFloat(item.oal),
      boxPrice: boxPrice > 0 ? boxPrice : undefined,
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

  rawRows.forEach((row) => {
    const item: any = {};

    for (const [csvCol, val] of Object.entries(row)) {
      const target = mapLookup.get(csvCol);
      if (!target || val === undefined || val === null) continue;
      item[target] = val.trim();
    }

    const rawType = (item.type || 'powder').toLowerCase();
    let type: ReloadingComponent['type'] = 'Powder';
    if (rawType.includes('primer')) type = 'Primer';
    else if (rawType.includes('bullet') || rawType.includes('projectile')) type = 'Bullet';
    else if (rawType.includes('brass') || rawType.includes('case')) type = 'Brass';

    const parsedQty = parseCleanFloat(item.quantity) ?? 0;

    const comp: Partial<ReloadingComponent> = {
      type,
      manufacturer: item.manufacturer || 'Unknown',
      name: item.name || item.model || 'Component',
      caliber: item.caliber || '',
      quantity: parsedQty,
      ...(type === 'Powder'
        ? { weightUnit: (item.unit || item.weightUnit || 'lbs') as any }
        : {}),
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
      type: normalizeAccessoryType(item.type),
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
        const present = mappedFirearmFields.get(item);
        const merged: Partial<Firearm> = { ...existing, id: existing.id };
        if (present) {
          for (const fieldKey of present) {
            if (fieldKey in item) {
              (merged as any)[fieldKey] = (item as any)[fieldKey];
            }
          }
        } else {
          for (const [k, v] of Object.entries(item)) {
            if (v !== undefined && v !== null && v !== '') {
              (merged as any)[k] = v;
            }
          }
        }
        merged.id = existing.id;
        toUpdate.push({
          existingId: existing.id,
          updatedItem: merged,
        });
      }
    } else {
      toInsert.push(item);
    }
  });

  return { toInsert, toUpdate, skippedCount };
};

/**
 * Resolves duplicates for Ammo based on caliber + manufacturer + projectile + grain + type.
 */
export const resolveAmmoDuplicates = (
  newAmmo: Ammo[],
  existingAmmo: Ammo[],
  mode: 'skip' | 'update' | 'import_all'
): DuplicateResolutionPlan<Ammo> => {
  if (mode === 'import_all') {
    return { toInsert: newAmmo, toUpdate: [], skippedCount: 0 };
  }

  const makeAmmoKey = (a: Partial<Ammo>): string =>
    `${a.caliber || ''}__${a.manufacturer || ''}__${a.projectile || ''}__${a.grain ?? ''}__${(a.type || 'factory').toLowerCase()}`
      .toLowerCase()
      .trim();

  const existingMap = new Map<string, Ammo>();
  existingAmmo.forEach((a) => {
    existingMap.set(makeAmmoKey(a), a);
  });

  const toInsert: Ammo[] = [];
  const pendingUpdatesById = new Map<number, { existingId: number; updatedItem: Partial<Ammo> }>();
  let skippedCount = 0;

  newAmmo.forEach((item) => {
    const key = makeAmmoKey(item);
    if (existingMap.has(key)) {
      const existing = existingMap.get(key)!;
      if (mode === 'skip') {
        skippedCount++;
      } else if (mode === 'update' && existing.id !== undefined) {
        const addedQty = Number(item.count) || 0;
        const prior = pendingUpdatesById.get(existing.id);
        if (prior) {
          prior.updatedItem.count = (Number(prior.updatedItem.count) || 0) + addedQty;
        } else {
          pendingUpdatesById.set(existing.id, {
            existingId: existing.id,
            updatedItem: {
              ...existing,
              count: (Number(existing.count) || 0) + addedQty,
            },
          });
        }
      }
    } else {
      toInsert.push(item);
    }
  });

  return { toInsert, toUpdate: Array.from(pendingUpdatesById.values()), skippedCount };
};
