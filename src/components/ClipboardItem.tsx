import React, { useState, useCallback, useEffect, useRef } from 'react';
import { AlignLeft, Code2, Image as ImageIcon, Pin, Trash2, Info, Maximize2 } from 'lucide-react';
import type { ClipboardItem } from '../types/clipboard';
import { formatDistanceToNowStrict, parseISO } from 'date-fns';

interface ContextMenuProps {
  x: number;
  y: number;
  item: ClipboardItem;
  onCopyPaste: () => void;
  onCopyOnly: () => void;
  onTogglePin: () => void;
  onViewDetails: () => void;
  onOpenFolder?: () => void;
  onDelete: () => void;
  onClose: () => void;
}

const ContextMenu: React.FC<ContextMenuProps> = ({
  x,
  y,
  item,
  onCopyPaste,
  onCopyOnly,
  onTogglePin,
  onViewDetails,
  onOpenFolder,
  onDelete,
  onClose,
}) => {
  useEffect(() => {
    const handleClick = () => onClose();
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('click', handleClick);
    document.addEventListener('keydown', handleEsc);
    return () => {
      document.removeEventListener('click', handleClick);
      document.removeEventListener('keydown', handleEsc);
    };
  }, [onClose]);

  return (
    <div className="context-menu" style={{ left: Math.min(x, 210), top: Math.min(y, 380) }}>
      <div className="context-item" onClick={onCopyPaste}>
        <span>📋</span> <span>Paste (↵)</span>
      </div>
      <div className="context-item" onClick={onCopyOnly}>
        <span>📑</span> <span>Copy (Ctrl+C)</span>
      </div>
      <div className="context-item" onClick={onTogglePin}>
        <span>{item.pinned ? '📍' : '📌'}</span> <span>{item.pinned ? 'Unpin' : 'Pin to Top'}</span>
      </div>
      <div className="context-item" onClick={onViewDetails}>
        <span>ℹ️</span> <span>View Details & Stats</span>
      </div>
      {item.file_path && onOpenFolder && (
        <div className="context-item" onClick={onOpenFolder}>
          <span>📁</span> <span>Open in Folder</span>
        </div>
      )}
      <div className="context-separator" />
      <div className="context-item danger" onClick={onDelete}>
        <span>🗑️</span> <span>Delete</span>
      </div>
    </div>
  );
};

interface ClipboardItemProps {
  item: ClipboardItem;
  index: number;
  isFocused: boolean;
  onPaste: (item: ClipboardItem) => void;
  onCopy: (item: ClipboardItem) => void;
  onTogglePin: (id: number) => void;
  onDelete: (id: number) => void;
  onOpenDetails: (item: ClipboardItem) => void;
  onOpenFolder?: (path: string) => void;
}

export const ClipboardItemCard: React.FC<ClipboardItemProps> = ({
  item,
  index,
  isFocused,
  onPaste,
  onCopy,
  onTogglePin,
  onDelete,
  onOpenDetails,
  onOpenFolder,
}) => {
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const cardRef = useRef<HTMLDivElement>(null);
  const quickKey = index < 9 ? index + 1 : null;

  useEffect(() => {
    if (isFocused && cardRef.current) {
      cardRef.current.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  }, [isFocused]);

  const handleContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setContextMenu({ x: e.clientX, y: e.clientY });
  }, []);

  const formatShortTime = (dateStr: string) => {
    try {
      const d = parseISO(dateStr);
      return formatDistanceToNowStrict(d, { addSuffix: false });
    } catch {
      return '';
    }
  };

  const formatBytes = (bytes: number) => {
    if (!bytes || bytes === 0) return '';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  };

  const renderIcon = () => {
    switch (item.type) {
      case 'code':
        return <Code2 className="item-type-icon icon-code" size={12} />;
      case 'image':
        return <ImageIcon className="item-type-icon icon-image" size={12} />;
      default:
        return <AlignLeft className="item-type-icon icon-text" size={12} />;
    }
  };

  return (
    <>
      <div
        ref={cardRef}
        className={`clipboard-item fluent-card ${item.type === 'image' ? 'card-image-type' : 'card-text-type'} ${isFocused ? 'focused' : ''} ${item.pinned ? 'pinned' : ''}`}
        onClick={() => onPaste(item)}
        onContextMenu={handleContextMenu}
      >
        {/* Card Header Bar */}
        <div className="card-top-bar">
          <div className="card-top-left">
            {quickKey && <span className="compact-quick-key">{quickKey}</span>}
            <div className={`card-type-tag tag-${item.type}`}>
              {renderIcon()}
              <span className="card-type-label">{item.type.toUpperCase()}</span>
            </div>
            {item.source_app && (
              <span className="card-app-tag" title={item.source_app}>
                {item.source_app.replace('.exe', '')}
              </span>
            )}
          </div>

          <div className="card-top-right" onClick={(e) => e.stopPropagation()}>
            <span className="compact-time">{formatShortTime(item.created_at)}</span>

            {item.pinned && (
              <span className="compact-pin-indicator" title="Pinned">
                <Pin size={10} />
              </span>
            )}

            {/* Hover Actions */}
            <div className="compact-hover-actions">
              <button
                className="compact-action-btn"
                title="Details & Info"
                onClick={() => onOpenDetails(item)}
              >
                <Info size={11} />
              </button>
              <button
                className={`compact-action-btn ${item.pinned ? 'pinned-active' : ''}`}
                title={item.pinned ? 'Unpin' : 'Pin to Top'}
                onClick={() => onTogglePin(item.id)}
              >
                <Pin size={11} />
              </button>
              <button
                className="compact-action-btn danger"
                title="Delete"
                onClick={() => onDelete(item.id)}
              >
                <Trash2 size={11} />
              </button>
            </div>
          </div>
        </div>

        {/* Card Content: Full Visible Image or Readable Text */}
        {item.type === 'image' && item.thumbnail ? (
          <div className="card-image-body">
            <div className="card-image-wrapper">
              <div
                className="card-image-blur-bg"
                style={{ backgroundImage: `url(${item.thumbnail})` }}
              />
              <img
                src={item.thumbnail}
                alt="Screenshot"
                className="card-preview-image"
                loading="lazy"
              />
              <button
                className="card-image-zoom-btn"
                title="View full resolution"
                onClick={(e) => {
                  e.stopPropagation();
                  onOpenDetails(item);
                }}
              >
                <Maximize2 size={12} />
              </button>
            </div>
            <div className="card-image-footer">
              <span className="image-dimension-text">{item.preview}</span>
              {item.file_size > 0 && (
                <span className="image-size-text">{formatBytes(item.file_size)}</span>
              )}
            </div>
          </div>
        ) : (
          <div className="card-text-body">
            <p className={`card-text-content ${item.type === 'code' ? 'code-font' : ''}`}>
              {item.preview}
            </p>
          </div>
        )}
      </div>

      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          item={item}
          onCopyPaste={() => {
            setContextMenu(null);
            onPaste(item);
          }}
          onCopyOnly={() => {
            setContextMenu(null);
            onCopy(item);
          }}
          onTogglePin={() => {
            setContextMenu(null);
            onTogglePin(item.id);
          }}
          onViewDetails={() => {
            setContextMenu(null);
            onOpenDetails(item);
          }}
          onOpenFolder={item.file_path && onOpenFolder ? () => {
            setContextMenu(null);
            onOpenFolder(item.file_path!);
          } : undefined}
          onDelete={() => {
            setContextMenu(null);
            onDelete(item.id);
          }}
          onClose={() => setContextMenu(null)}
        />
      )}
    </>
  );
};
