import React from 'react';
import { ClipboardItemComponent } from './ClipboardItem';
import { EmptyState } from '../../components/EmptyState';
import type { ClipboardItem } from '../../types/clipboard';

interface ClipboardListProps {
  items: ClipboardItem[];
  focusedIndex: number;
  copiedId: number | null;
  searchQuery: string;
  activeTab: string;
  onCopy: (item: ClipboardItem) => void;
  onTogglePin: (e: React.MouseEvent, id: number) => void;
  onDelete: (e: React.MouseEvent, id: number) => void;
}

export const ClipboardList: React.FC<ClipboardListProps> = ({
  items, focusedIndex, copiedId, searchQuery, activeTab,
  onCopy, onTogglePin, onDelete,
}) => (
  <div className="items-list">
    {items.length > 0 ? (
      items.slice(0, 100).map((item, index) => (
        <ClipboardItemComponent
          key={item.id}
          item={item}
          isFocused={focusedIndex === index}
          isCopied={copiedId === item.id}
          onCopy={onCopy}
          onTogglePin={onTogglePin}
          onDelete={onDelete}
        />
      ))
    ) : (
      <EmptyState searchQuery={searchQuery} activeTab={activeTab} />
    )}
  </div>
);
