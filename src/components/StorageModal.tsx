import React from 'react';
import { X, HardDrive, FolderOpen, Database, Images, CheckCircle2 } from 'lucide-react';
import type { StorageInfo } from '../types/clipboard';

interface StorageModalProps {
  info: StorageInfo | null;
  isOpen: boolean;
  onClose: () => void;
  onOpenFolder: () => void;
  onClearUnpinned: () => void;
}

export const StorageModal: React.FC<StorageModalProps> = ({
  info,
  isOpen,
  onClose,
  onOpenFolder,
  onClearUnpinned,
}) => {
  if (!isOpen || !info) return null;

  const formatBytes = (bytes: number) => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-content" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div className="modal-title">
            <HardDrive size={18} className="modal-icon" />
            <h2>Lifetime Storage & Performance</h2>
          </div>
          <button className="icon-btn" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="modal-body">
          <p className="modal-desc">
            All your clips, code, and images are stored locally in an organized folder structure on your PC. No cloud, 100% private and ultra-fast.
          </p>

          <div className="stats-grid">
            <div className="stat-card">
              <div className="stat-title"><Database size={13} /> Total Clips</div>
              <div className="stat-value">{info.total_clips.toLocaleString()}</div>
            </div>
            <div className="stat-card">
              <div className="stat-title"><Images size={13} /> Saved Images</div>
              <div className="stat-value">{info.total_images.toLocaleString()}</div>
            </div>
            <div className="stat-card">
              <div className="stat-title">Database Size</div>
              <div className="stat-value">{formatBytes(info.db_size_bytes)}</div>
            </div>
            <div className="stat-card">
              <div className="stat-title">Images Size</div>
              <div className="stat-value">{formatBytes(info.images_size_bytes)}</div>
            </div>
          </div>

          <div className="folder-info-box">
            <span className="folder-label">Storage Location:</span>
            <code className="folder-path">{info.storage_path}</code>
          </div>

          <div className="modal-actions">
            <button className="btn btn-primary" onClick={onOpenFolder}>
              <FolderOpen size={14} /> Open Storage Folder
            </button>
            <button className="btn btn-danger" onClick={onClearUnpinned}>
              Clear Unpinned History
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
