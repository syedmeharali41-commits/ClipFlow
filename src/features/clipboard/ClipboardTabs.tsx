import React from 'react';
import type { FilterTab } from '../../types/clipboard';

interface TabCounts {
  all: number;
  pinned: number;
  image: number;
}

interface ClipboardTabsProps {
  activeTab: FilterTab;
  counts: TabCounts;
  onChange: (tab: FilterTab) => void;
}

export const ClipboardTabs: React.FC<ClipboardTabsProps> = ({ activeTab, counts, onChange }) => {
  // Image count includes pinned images for accurate tab display
  const imageCount = counts.image + counts.pinned;
  return (
  <div className="simple-tabs">
    <button
      className={`simple-tab ${activeTab === 'all' ? 'active' : ''}`}
      onClick={() => onChange('all')}
    >
      All ({counts.all})
    </button>
    <button
      className={`simple-tab ${activeTab === 'pinned' ? 'active' : ''}`}
      onClick={() => onChange('pinned')}
    >
      Pinned ({counts.pinned})
    </button>
    <button
      className={`simple-tab ${activeTab === 'image' ? 'active' : ''}`}
      onClick={() => onChange('image')}
    >
      Images ({imageCount})
    </button>
  </div>
  );
};
