import React from 'react';
import { X, Copy, CornerDownLeft, FolderOpen, AlignLeft, Code2, Image as ImageIcon, Laptop, Clock, FileText, HardDrive, Pin } from 'lucide-react';
import type { ClipboardItem } from '../types/clipboard';
import { format, parseISO, formatDistanceToNow } from 'date-fns';

interface ClipDetailsModalProps {
  item: ClipboardItem | null;
  isOpen: boolean;
  onClose: () => void;
  onPaste: (item: ClipboardItem) => void;
  onCopy: (item: ClipboardItem) => void;
  onTogglePin: (id: number) => void;
  onOpenFolder?: (path: string) => void;
}

export const ClipDetailsModal: React.FC<ClipDetailsModalProps> = ({
  item,
  isOpen,
  onClose,
  onPaste,
  onCopy,
  onTogglePin,
  onOpenFolder,
}) => {
  if (!isOpen || !item) return null;

  const formatExactDate = (dateStr: string) => {
    try {
      const parsed = parseISO(dateStr);
      return `${format(parsed, 'PPpp')} (${formatDistanceToNow(parsed, { addSuffix: true })})`;
    } catch {
      return dateStr;
    }
  };

  const renderTypeBadge = () => {
    switch (item.type) {
      case 'code':
        return (
          <span className="format-badge badge-code">
            <Code2 size={11} /> CODE
          </span>
        );
      case 'image':
        return (
          <span className="format-badge badge-image">
            <ImageIcon size={11} /> IMAGE
          </span>
        );
      default:
        return (
          <span className="format-badge badge-text">
            <AlignLeft size={11} /> TEXT
          </span>
        );
    }
  };

  const fullContent = item.full_text || item.preview;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-content clip-details-modal" onClick={(e) => e.stopPropagation()}>
        {/* Modal Header */}
        <div className="modal-header">
          <div className="modal-title">
            <h2>Clip Details</h2>
            {renderTypeBadge()}
            {item.pinned && (
              <span className="format-badge badge-pinned" style={{ background: 'rgba(245, 158, 11, 0.15)', color: '#f59e0b' }}>
                <Pin size={10} /> PINNED
              </span>
            )}
          </div>
          <button className="icon-btn" onClick={onClose} title="Close (Esc)">
            <X size={15} />
          </button>
        </div>

        {/* Modal Body */}
        <div className="modal-body">
          {/* Content Preview Box */}
          <div className="details-preview-box">
            {item.type === 'image' && item.thumbnail ? (
              <div className="details-image-view">
                <img src={item.thumbnail} alt="Full Preview" className="details-full-image" />
                <span className="details-image-caption">{item.preview}</span>
              </div>
            ) : (
              <pre className={`details-text-area ${item.type === 'code' ? 'code-font' : ''}`}>
                <code>{fullContent}</code>
              </pre>
            )}
          </div>

          {/* Metadata Grid */}
          <div className="details-meta-list">
            {item.source_app && (
              <div className="details-meta-item">
                <span className="meta-key">
                  <Laptop size={12} /> Source Application
                </span>
                <span className="meta-val app-highlight">{item.source_app}</span>
              </div>
            )}

            <div className="details-meta-item">
              <span className="meta-key">
                <Clock size={12} /> Copied Time
              </span>
              <span className="meta-val">{formatExactDate(item.created_at)}</span>
            </div>

            {item.type !== 'image' && (
              <div className="details-meta-item">
                <span className="meta-key">
                  <FileText size={12} /> Length & Words
                </span>
                <span className="meta-val">
                  {item.char_count.toLocaleString()} characters • {item.word_count.toLocaleString()} words
                </span>
              </div>
            )}

            <div className="details-meta-item">
              <span className="meta-key">
                <HardDrive size={12} /> Size on Disk
              </span>
              <span className="meta-val">
                {item.file_size > 1024
                  ? `${(item.file_size / 1024).toFixed(2)} KB`
                  : `${item.file_size} Bytes`}
              </span>
            </div>

            {item.file_path && (
              <div className="details-meta-item full-width">
                <span className="meta-key">
                  <FolderOpen size={12} /> Stored Location
                </span>
                <code className="meta-val code-path">{item.file_path}</code>
              </div>
            )}
          </div>

          {/* Modal Action Buttons */}
          <div className="details-actions">
            <button
              className="btn btn-primary"
              onClick={() => {
                onClose();
                onPaste(item);
              }}
            >
              <CornerDownLeft size={13} /> Paste Directly (↵)
            </button>
            <button
              className="btn btn-secondary"
              onClick={() => {
                onCopy(item);
              }}
            >
              <Copy size={13} /> Copy to Clipboard
            </button>
            <button
              className={`btn btn-secondary ${item.pinned ? 'active-pin' : ''}`}
              onClick={() => onTogglePin(item.id)}
            >
              <Pin size={13} /> {item.pinned ? 'Unpin' : 'Pin to Top'}
            </button>
            {item.file_path && onOpenFolder && (
              <button
                className="btn btn-secondary"
                onClick={() => onOpenFolder(item.file_path!)}
              >
                <FolderOpen size={13} /> Open in Explorer
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
