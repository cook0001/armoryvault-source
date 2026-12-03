/**
 * @vitest-environment jsdom
 */
import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { AmmoModal } from './AmmoModal';

describe('AmmoModal Regression Tests', () => {
  const storageLocations = [
    {
      id: 3,
      name: '9mm Ammo Can',
      type: 'AmmoCan' as const,
      firearmIds: [],
      accessoryIds: [],
      ammoIds: [42],
      componentIds: [],
    },
  ];

  beforeEach(() => {
    window.api = {
      ...window.api,
      getSkus: vi.fn().mockResolvedValue({}),
      lookupUPC: vi.fn(),
    } as any;
  });

  test('initializes count to 0 in isAddingStockMode and hydrates storageLocationId when editing', () => {
    const editingAmmo = {
      id: 42,
      type: 'factory' as const,
      caliber: '9mm Luger',
      manufacturer: 'Federal',
      count: 500,
    };

    render(
      <AmmoModal
        isOpen={true}
        onClose={() => {}}
        onSave={vi.fn()}
        editingAmmo={editingAmmo as any}
        isAddingStockMode={true}
        storageLocations={storageLocations}
        ammoList={[editingAmmo as any]}
      />
    );

    expect(screen.getByText('Rounds to Add *')).toBeDefined();
    const numInput = screen.getByPlaceholderText('e.g. 500') as HTMLInputElement;
    expect(numInput.value).toBe('0');
    const storageSelect = document.body.querySelector(
      'select[name="storageLocationId"]'
    ) as HTMLSelectElement;
    expect(storageSelect).not.toBeNull();
    expect(storageSelect.value).toBe('3');
  });

  test('accepts initialData when opening in add mode', () => {
    render(
      <AmmoModal
        isOpen={true}
        onClose={() => {}}
        onSave={vi.fn()}
        editingAmmo={null}
        initialData={{ caliber: '.308 Win', manufacturer: 'Hornady', count: 20 }}
        storageLocations={storageLocations}
        ammoList={[]}
      />
    );

    expect(screen.getByDisplayValue('.308 Win')).toBeDefined();
    expect(screen.getByDisplayValue('Hornady')).toBeDefined();
    expect(screen.getByDisplayValue('20')).toBeDefined();
  });

  test('closes on Escape key press', () => {
    const onClose = vi.fn();
    render(
      <AmmoModal
        isOpen={true}
        onClose={onClose}
        onSave={vi.fn()}
        editingAmmo={null}
        storageLocations={storageLocations}
        ammoList={[]}
      />
    );

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
