import React from 'react';

interface EmptyStateProps {
  searchQuery: string;
  activeTab: string;
}

const messages = {
  all:     { icon: '📋', title: 'No clipboard history', sub: 'Copy something to get started!' },
  pinned:  { icon: '📌', title: 'No pinned items', sub: 'Pin items to keep them forever' },
  unpinned:{ icon: '🗑️', title: 'No unpinned items', sub: 'Great job! Your history is clean' },
  text:    { icon: '📝', title: 'No text items', sub: 'Copy some text to see it here' },
  html:    { icon: '🌐', title: 'No HTML items', sub: 'Copy HTML content to see it here' },
  image:   { icon: '🖼️', title: 'No images', sub: 'Copy an image to see it here' },
};

export const EmptyState: React.FC<EmptyStateProps> = ({ searchQuery, activeTab }) => {
  const msg = messages[activeTab as keyof typeof messages] || messages.all;

  return (
    <div className="empty-tab">
      <div className="empty-icon">{msg.icon}</div>
      <p>{searchQuery ? 'No results found' : msg.title}</p>
      {!searchQuery && <p className="empty-sub">{msg.sub}</p>}
    </div>
  );
};