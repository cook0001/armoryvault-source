import React, { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useEscapeKey } from '../../../utils/useEscapeKey';

export interface SoldFormData {
  seller_name: string;
  sold_to_name: string;
  sold_date: string;
  sold_price: string;
  sale_notes: string;
}

interface MarkAsSoldModalProps {
  isOpen: boolean;
  onClose: () => void;
  onConfirmSale: (formData: SoldFormData) => void | Promise<void>;
  initialData?: Partial<SoldFormData>;
}

export const MarkAsSoldModal: React.FC<MarkAsSoldModalProps> = ({
  isOpen,
  onClose,
  onConfirmSale,
  initialData,
}) => {
  const createInitialForm = (): SoldFormData => ({
    seller_name: initialData?.seller_name || '',
    sold_to_name: initialData?.sold_to_name || '',
    sold_date: initialData?.sold_date || new Date().toISOString().split('T')[0],
    sold_price: initialData?.sold_price || '',
    sale_notes: initialData?.sale_notes || '',
  });

  const [sellForm, setSellForm] = useState<SoldFormData>(createInitialForm);

  useEffect(() => {
    if (isOpen) {
      setSellForm(createInitialForm());
    }
  }, [isOpen, initialData]);

  useEscapeKey(isOpen, onClose);

  if (!isOpen) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    await onConfirmSale(sellForm);
  };

  return createPortal(
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>Mark Firearm as Sold</h2>
        <form onSubmit={handleSubmit}>
          <div className="form-group">
            <label>Your Name (Seller)</label>
            <input
              required
              type="text"
              className="form-input"
              value={sellForm.seller_name}
              onChange={(e) => setSellForm({ ...sellForm, seller_name: e.target.value })}
              placeholder="e.g. John Doe"
            />
          </div>
          <div className="form-group">
            <label>Buyer / Transfer FFL Name</label>
            <input
              required
              type="text"
              className="form-input"
              value={sellForm.sold_to_name}
              onChange={(e) => setSellForm({ ...sellForm, sold_to_name: e.target.value })}
              placeholder="e.g. Jane Smith or Local FFL"
            />
          </div>
          <div className="form-group">
            <label>Sale Date</label>
            <input
              required
              type="date"
              className="form-input"
              value={sellForm.sold_date}
              onChange={(e) => setSellForm({ ...sellForm, sold_date: e.target.value })}
            />
          </div>
          <div className="form-group">
            <label>Sale Price ($)</label>
            <input
              required
              type="number"
              min="0"
              step="0.01"
              className="form-input"
              value={sellForm.sold_price}
              onChange={(e) => setSellForm({ ...sellForm, sold_price: e.target.value })}
            />
          </div>
          <div className="form-group">
            <label>Sale Notes (Optional)</label>
            <textarea
              rows={3}
              className="form-input"
              value={sellForm.sale_notes}
              onChange={(e) => setSellForm({ ...sellForm, sale_notes: e.target.value })}
              placeholder="FFL license number, included accessories, or transfer notes..."
            />
          </div>
          <div className="modal-actions">
            <button type="button" className="btn-secondary" onClick={onClose}>
              Cancel
            </button>
            <button type="submit" className="btn-primary">
              Confirm Sale
            </button>
          </div>
        </form>
      </div>
    </div>,
    document.body
  );
};
