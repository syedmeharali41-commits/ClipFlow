import React from 'react';
import { HardDrive, Trash2 } from 'lucide-react';

interface HeaderProps {
  onOpenStorage: () => void;
  onClearHistory: () => void;
}

export const Header: React.FC<HeaderProps> = ({ onOpenStorage, onClearHistory }) => {
  return (
    <header className="header">
      <div className="header-left">
        <h1 className="title">ClipFlow</h1>
        <span className="version-pill">v2.0</span>
      </div>
      <div className="header-actions">
        <button
          className="icon-btn"
          title="Storage & Folders"
          onClick={onOpenStorage}
        >
          <HardDrive size={13} />
        </button>
        <button
          className="icon-btn danger"
          title="Clear Unpinned History"
          onClick={onClearHistory}
        >
          <Trash2 size={13} />
        </button>
      </div>
    </header>
  );
};
