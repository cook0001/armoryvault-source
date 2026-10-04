import { describe, expect, it } from 'vitest';
import { escapeCSV, exportToCSV } from './csvExport';
import type { Firearm } from '../types';

describe('CSV Exporter & Formula Injection Sanitization', () => {
  it('escapes standard text and quotes properly', () => {
    expect(escapeCSV('Colt')).toBe('"Colt"');
    expect(escapeCSV('Python "Custom"')).toBe('"Python ""Custom"""');
    expect(escapeCSV(null)).toBe('""');
    expect(escapeCSV(undefined)).toBe('""');
    expect(escapeCSV(123)).toBe('"123"');
  });

  it('mitigates CSV formula injection (CWE-1236) by prefixing dangerous characters with single quote', () => {
    expect(escapeCSV('=cmd|\' /C calc\'!A0')).toBe('"\'' + '=cmd|\' /C calc\'!A0"');
    expect(escapeCSV('+SUM(1,2)')).toBe('"\'' + '+SUM(1,2)"');
    expect(escapeCSV('-10+20')).toBe('"\'' + '-10+20"');
    expect(escapeCSV('@HYPERLINK("evil.com")')).toBe('"\'' + '@HYPERLINK(""evil.com"")"');
    expect(escapeCSV('\tmalicious')).toBe('"\'' + '\tmalicious"');
  });

  it('exports an array of firearms to RFC-compliant CSV format with header', () => {
    const mockFirearms: Firearm[] = [
      {
        id: 1,
        make: 'Glock',
        model: '19 Gen 5',
        serial_number: 'ABC1234',
        caliber: '9mm',
        barrel_length: '4.02 in',
        action_type: 'Semi-Auto',
        purchase_date: '2023-01-15',
        purchase_price: 549.99,
        condition: 'Excellent',
        is_sold: false,
        created_at: 1000,
        updated_at: 1000,
      } as any,
    ];

    const csv = exportToCSV(mockFirearms);
    expect(csv).toContain('ID,Make,Model,Serial Number,Caliber');
    expect(csv).toContain('1,"Glock","19 Gen 5","ABC1234","9mm"');
  });
});
