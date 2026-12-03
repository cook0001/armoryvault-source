import { useEffect } from 'react';

/**
 * Invokes `onClose` when Escape is pressed while `isOpen` is true.
 */
export const useEscapeKey = (isOpen: boolean, onClose: () => void, enabled = true): void => {
  useEffect(() => {
    if (!isOpen || !enabled) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, onClose, enabled]);
};
