/**
 * @vitest-environment jsdom
 */
import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, test } from 'vitest';
import { CommandPalette } from './CommandPalette';

describe('CommandPalette', () => {
  test('opens via Cmd/Ctrl+K with expected CSS classes and closes on Escape', () => {
    const { container } = render(
      <MemoryRouter>
        <CommandPalette />
      </MemoryRouter>
    );

    expect(screen.queryByRole('dialog', { name: 'Command Palette' })).toBeNull();

    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });

    const dialog = screen.getByRole('dialog', { name: 'Command Palette' });
    expect(dialog).toBeDefined();
    expect(container.querySelector('.command-palette-overlay')).not.toBeNull();
    expect(container.querySelector('.command-palette')).not.toBeNull();
    expect(container.querySelector('.command-palette-input-wrap')).not.toBeNull();
    expect(container.querySelector('.command-palette-results')).not.toBeNull();

    fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Command Palette' })).toBeNull();
  });
});
