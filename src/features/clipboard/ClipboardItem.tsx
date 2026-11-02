import React, { useState, useCallback } from 'react';
import DOMPurify from 'dompurify';
import { Clock, Pin, Trash2, AlignLeft, Code2, FileText, Image } from 'lucide-react';
import { safeFormat } from '../../utils/formatDate';
import type { ClipboardItem } from '../../types/clipboard';

// ─── Format badge ─────────────────────────────────────────────────────────────
const FormatBadge = React.memo(({ type }: { type: ClipboardItem['type'] }) => {
  const map = {
    text:  { label: 'TEXT',  cls: 'badge-text',  Icon: AlignLeft },
    html:  { label: 'HTML',  cls: 'badge-html',  Icon: Code2 },
    rtf:   { label: 'RTF',   cls: 'badge-rtf',   Icon: FileText },
    image: { label: 'IMAGE', cls: 'badge-image', Icon: Image },
  };
  const { label, cls, Icon } = map[type] || map.text;
  return (
    <span className={`format-badge ${cls}`}>
      <Icon size={9} />
      {label}
    </span>
  );
});
FormatBadge.displayName = 'FormatBadge';

// ─── Context Menu ──────────────────────────────────────────────────────────────
interface ContextMenuProps {
  x: number;
  y: number;
  item: ClipboardItem;
  onCopy: () => void;
  onTogglePin: () => void;
  onDelete: () => void;
  onClose: () => void;
}

const ContextMenu: React.FC<ContextMenuProps> = ({ x, y, item, onCopy, onTogglePin, onDelete, onClose }) => {
  React.useEffect(() => {
    const handleClick = () => onClose();
    const handleEsc = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    document.addEventListener('click', handleClick);
    document.addEventListener('keydown', handleEsc);
    return () => {
      document.removeEventListener('click', handleClick);
      document.removeEventListener('keydown', handleEsc);
    };
  }, [onClose]);

  return (
    <div className="context-menu" style={{ left: x, top: y }}>
      <div className="context-item" onClick={onCopy}>
        <span>📋</span> <span>Copy & Paste</span>
      </div>
      <div className="context-item" onClick={onTogglePin}>
        <span>{item.pinned ? '📌' : '📍'}</span> <span>{item.pinned ? 'Unpin' : 'Pin'}</span>
      </div>
      <div className="context-separator" />
      <div className="context-item danger" onClick={onDelete}>
        <span>🗑️</span> <span>Delete</span>
      </div>
    </div>
  );
};

// ─── Single clipboard item ────────────────────────────────────────────────────
interface ClipboardItemProps {
  item: ClipboardItem;
  isFocused: boolean;
  isCopied: boolean;
  onCopy: (item: ClipboardItem) => void;
  onTogglePin: (e: React.MouseEvent, id: number) => void;
  onDelete: (e: React.MouseEvent, id: number) => void;
}

export const ClipboardItemComponent = React.memo(({
  item, isFocused, isCopied,
  onCopy, onTogglePin, onDelete,
}: ClipboardItemProps) => {
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);

  const handleContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setContextMenu({ x: e.clientX, y: e.clientY });
  }, []);

  const handleCopy = useCallback(() => onCopy(item), [item, onCopy]);
  const handleTogglePin = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    setContextMenu(null);
    onTogglePin(e, item.id);
  }, [item.id, onTogglePin]);
  const handleDelete = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    setContextMenu(null);
    onDelete(e, item.id);
  }, [item.id, onDelete]);

  return (
    <>
      <div
        className={`clipboard-item ${item.pinned ? 'pinned' : ''} ${isFocused ? 'focused' : ''} ${isCopied ? 'pasted-flash' : ''}`}
        onClick={handleCopy}
        onContextMenu={handleContextMenu}
      >
        {item.pinned && <span className="pinned-indicator">Pinned</span>}
        <div className="item-content">
          {isCopied && <span className="copied-badge">✓ Pasted</span>}

          {item.type === 'image' && item.image ? (
            <div className="image-preview-wrap">
              <img src={item.image} alt="Clipboard image" className="image-preview" />
            </div>
          ) : item.type === 'html' && item.html ? (
            <div className="html-preview">
              {DOMPurify.sanitize(item.html, { USE_PROFILES: { html: false }, ALLOWED_TAGS: [] })}
            </div>
          ) : (
            <p className="item-text">{item.text || '(Empty)'}</p>
          )}

          <div className="item-meta">
            <FormatBadge type={item.type} />
            <Clock size={11} />
            <span>{safeFormat(item.timestamp, 'dd MMM, hh:mm a', 'Unknown')}</span>
          </div>
        </div>

        <div className="item-actions">
          <button
            className={`action-btn pin ${item.pinned ? 'active' : ''}`}
            onClick={handleTogglePin}
            title={item.pinned ? 'Unpin' : 'Pin'}
          >
            <Pin size={14} fill={item.pinned ? 'currentColor' : 'none'} stroke="currentColor" />
          </button>
          <button
            className="action-btn delete"
            onClick={handleDelete}
            title="Delete"
          >
            <Trash2 size={14} />
          </button>
        </div>
      </div>

      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          item={item}
          onCopy={() => { handleCopy(); setContextMenu(null); }}
          onTogglePin={handleTogglePin}
          onDelete={handleDelete}
          onClose={() => setContextMenu(null)}
        />
      )}
    </>
  );
}, (prev, next) => {
  return (
    prev.isFocused  === next.isFocused  &&
    prev.isCopied   === next.isCopied   &&
    prev.item.id     === next.item.id     &&
    prev.item.pinned === next.item.pinned &&
    prev.item.text   === next.item.text   &&
    prev.item.type   === next.item.type   &&
    prev.item.image  === next.item.image
  );
});

ClipboardItemComponent.displayName = 'ClipboardItemComponent';