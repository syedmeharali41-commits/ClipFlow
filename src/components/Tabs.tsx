import React from 'react';
import type { FilterTab } from '../types/clipboard';

interface TabsProps {
  activeTab: FilterTab;
  onTabChange: (tab: FilterTab) => void;
  counts: Record<FilterTab, number>;
}

export const Tabs: React.FC<TabsProps> = ({ activeTab, onTabChange, counts }) => {
  const tabs: { id: FilterTab; label: string }[] = [
    { id: 'all', label: 'All' },
    { id: 'text', label: 'Text' },
    { id: 'image', label: 'Images' },
    { id: 'code', label: 'Code' },
    { id: 'pinned', label: 'Pinned' },
  ];

  return (
    <div className="simple-tabs">
      {tabs.map((tab) => (
        <button
          key={tab.id}
          className={`simple-tab ${activeTab === tab.id ? 'active' : ''}`}
          onClick={() => onTabChange(tab.id)}
        >
          {tab.label}
          <span className="tab-count">{counts[tab.id] || 0}</span>
        </button>
      ))}
    </div>
  );
};
