import { Search, X } from 'lucide-react';
import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { getStoredTheme, type ThemeConfig } from '../utils/themeEngine';

interface CommandItem {
  id: string;
  label: string;
  sublabel?: string;
  action: () => void;
  keywords?: string[];
}

export const CommandPalette: React.FC = () => {
  const [isOpen, setIsOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [theme, setTheme] = useState<ThemeConfig>(() => getStoredTheme());
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();

  useEffect(() => {
    const onTheme = (e: Event) => {
      const detail = (e as CustomEvent<ThemeConfig>).detail;
      if (detail) setTheme(detail);
    };
    window.addEventListener('armoryvault-theme-change', onTheme);
    return () => window.removeEventListener('armoryvault-theme-change', onTheme);
  }, []);

  const close = useCallback(() => {
    setIsOpen(false);
    setQuery('');
    setSelectedIndex(0);
  }, []);

  const commands: CommandItem[] = useMemo(() => {
    const list: CommandItem[] = [
      {
        id: 'nav-dashboard',
        label: 'Go to Dashboard',
        sublabel: 'Firearms inventory overview',
        action: () => navigate('/'),
        keywords: ['home', 'overview', 'main', 'firearms'],
      },
      {
        id: 'nav-add-firearm',
        label: 'Add New Firearm',
        sublabel: 'Create a new inventory entry',
        action: () => navigate('/add'),
        keywords: ['new', 'create', 'gun', 'rifle', 'pistol'],
      },
      {
        id: 'nav-ammo',
        label: theme.sections.reloading ? 'Go to Ammo & Reloading' : 'Go to Ammunition Inventory',
        sublabel: 'Ammunition stock and handloads',
        action: () => navigate('/ammo'),
        keywords: ['ammunition', 'rounds', 'cartridges', 'bullets'],
      },
      {
        id: 'nav-accessories',
        label: 'Go to Accessories',
        sublabel: 'Optics, suppressors, lights, mounts, magazines',
        action: () => navigate('/accessories'),
        keywords: ['optics', 'scopes', 'suppressors', 'lights', 'holsters'],
      },
      {
        id: 'nav-storage',
        label: 'Go to Storage Organizer',
        sublabel: 'Safes, cases, and ammo cans',
        action: () => navigate('/storage'),
        keywords: ['safe', 'case', 'organize', 'location', 'container'],
      },
    ];

    if (theme.sections.reloading) {
      list.push({
        id: 'nav-components',
        label: 'Go to Reloading Components',
        sublabel: 'Powder, primers, brass, bullets',
        action: () => navigate('/components'),
        keywords: ['powder', 'primers', 'brass', 'handload'],
      });
    }

    if (theme.sections.maintenance) {
      list.push({
        id: 'nav-maintenance',
        label: 'Go to Maintenance',
        sublabel: 'Cleaning, parts ledger, and service schedules',
        action: () => navigate('/maintenance'),
        keywords: ['cleaning', 'service', 'repair', 'schedule'],
      });
    }

    if (theme.sections.boundBook) {
      list.push({
        id: 'nav-bound-book',
        label: 'Go to Bound Book',
        sublabel: 'Acquisition & Disposition records',
        action: () => navigate('/bound-book'),
        keywords: ['a&d', 'records', 'ffl', 'ledger'],
      });
    }

    if (theme.sections.nfa) {
      list.push({
        id: 'nav-nfa',
        label: 'Go to NFA Tracker',
        sublabel: 'Form 1, Form 4, SBR, suppressor tax stamps',
        action: () => navigate('/nfa-tracker'),
        keywords: ['nfa', 'form4', 'sbr', 'stamp', 'tax'],
      });
    }

    if (theme.sections.labels) {
      list.push({
        id: 'nav-labels',
        label: 'Go to Label Studio',
        sublabel: 'Batch QR and storage label printing',
        action: () => navigate('/labels'),
        keywords: ['labels', 'qr', 'print', 'barcode'],
      });
    }

    list.push({
      id: 'action-activity-log',
      label: 'View Activity Log',
      sublabel: 'Timeline of vault events and changes',
      action: () => window.dispatchEvent(new Event('armoryvault-open-activity-log')),
      keywords: ['audit', 'history', 'timeline', 'log', 'activity'],
    });

    return list;
  }, [navigate, theme.sections]);

  const filtered = useMemo(() => {
    if (!query.trim()) return commands;
    const lower = query.toLowerCase();
    return commands.filter(
      (cmd) =>
        cmd.label.toLowerCase().includes(lower) ||
        (cmd.sublabel && cmd.sublabel.toLowerCase().includes(lower)) ||
        (cmd.keywords && cmd.keywords.some((k) => k.includes(lower)))
    );
  }, [commands, query]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
        e.preventDefault();
        setIsOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);

  useEffect(() => {
    if (isOpen) {
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [isOpen]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [filtered.length]);

  useEffect(() => {
    const selectedEl = listRef.current?.children[selectedIndex] as HTMLElement | undefined;
    if (selectedEl && typeof selectedEl.scrollIntoView === 'function') {
      selectedEl.scrollIntoView({ block: 'nearest' });
    }
  }, [selectedIndex]);

  const handleInputKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev + 1) % Math.max(filtered.length, 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev - 1 + Math.max(filtered.length, 1)) % Math.max(filtered.length, 1));
    } else if (e.key === 'Enter' && filtered[selectedIndex]) {
      e.preventDefault();
      filtered[selectedIndex].action();
      close();
    }
  };

  if (!isOpen) return null;

  return (
    <div className="command-palette-backdrop" onClick={close}>
      <div
        className="command-palette-modal"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Command Palette"
      >
        <div className="command-palette-input-row">
          <Search size={18} className="command-palette-search-icon" />
          <input
            ref={inputRef}
            type="text"
            className="command-palette-input"
            placeholder="Jump to view or action..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleInputKeyDown}
          />
          <button type="button" className="btn-icon" onClick={close} aria-label="Close">
            <X size={16} />
          </button>
        </div>

        <div ref={listRef} className="command-palette-list">
          {filtered.length === 0 ? (
            <div className="command-palette-empty">No matching commands</div>
          ) : (
            filtered.map((cmd, idx) => (
              <button
                key={cmd.id}
                type="button"
                className={`command-palette-item ${idx === selectedIndex ? 'selected' : ''}`}
                onClick={() => {
                  cmd.action();
                  close();
                }}
                onMouseEnter={() => setSelectedIndex(idx)}
              >
                <span className="command-palette-label">{cmd.label}</span>
                {cmd.sublabel && <span className="command-palette-sublabel">{cmd.sublabel}</span>}
              </button>
            ))
          )}
        </div>

        <div className="command-palette-footer">
          <span>Arrows to navigate</span>
          <span>Enter to open</span>
          <span>Esc to close</span>
        </div>
      </div>
    </div>
  );
};
