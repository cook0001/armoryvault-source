/**
 * @vitest-environment jsdom
 */

import { render, screen, waitFor } from '@testing-library/react';
import React from 'react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, test } from 'vitest';
import { Dashboard } from './Dashboard';

describe('Dashboard Component', () => {
  test('renders dashboard heading', async () => {
    render(
      <MemoryRouter>
        <Dashboard />
      </MemoryRouter>
    );
    await waitFor(() => {
      expect(screen.getByText('Inventory Dashboard')).toBeDefined();
    });
  });

  test('loads and displays firearms from mock API', async () => {
    render(
      <MemoryRouter>
        <Dashboard />
      </MemoryRouter>
    );

    // Wait for the mock data to appear
    await waitFor(() => {
      expect(screen.getByText('Glock')).toBeDefined();
      expect(screen.getByText('19 Gen 5')).toBeDefined();
      expect(screen.getByText('GLK12345')).toBeDefined();
    });
  });

  test('renders Storage & Physical Security Overview and container badge on firearm card', async () => {
    render(
      <MemoryRouter>
        <Dashboard />
      </MemoryRouter>
    );

    await waitFor(() => {
      expect(screen.getByText('Storage & Physical Security Overview')).toBeDefined();
      expect(screen.getAllByText('Liberty Safe').length).toBeGreaterThan(0);
      expect(screen.getByText('Valuations Visible')).toBeDefined();
    });
  });

  test('does not tag modern NRA-graded firearms as C&R, but tags explicit C&R firearm types', async () => {
    window.api.getFirearms = async () => [
      {
        id: 10,
        make: 'Ruger',
        model: 'Super Blackhawk',
        serial_number: '88-12345',
        caliber: '.44 Magnum',
        firearm_type: 'Revolver',
        condition: 'NRA Excellent (98-100%)',
        is_sold: false,
      } as any,
      {
        id: 11,
        make: 'Springfield',
        model: 'M1 Garand',
        serial_number: '1234567',
        caliber: '.30-06 Springfield',
        firearm_type: 'Curio & Relic (C&R) Rifle',
        condition: 'CMP Service Grade',
        is_sold: false,
      } as any,
    ];

    render(
      <MemoryRouter>
        <Dashboard />
      </MemoryRouter>
    );

    await waitFor(() => {
      expect(screen.getByText('Super Blackhawk')).toBeDefined();
      expect(screen.getByText('M1 Garand')).toBeDefined();
    });

    // Exactly one C&R card badge (on M1 Garand, NOT on Ruger Super Blackhawk)
    const crBadges = document.querySelectorAll('.status-badge');
    const crTexts = Array.from(crBadges)
      .map((el) => el.textContent?.trim())
      .filter((t) => t === 'C&R');
    expect(crTexts).toHaveLength(1);
  });
});
