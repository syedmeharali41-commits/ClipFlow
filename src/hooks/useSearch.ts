// ─── React hook: useSearch ────────────────────────────────────────────────────
import { useState, useMemo, useCallback } from 'react';
import type { ClipboardItem, FilterTab } from '../types/clipboard';
import { searchableDate } from '../utils/formatDate';

export function useSearch(items: ClipboardItem[], activeTab: FilterTab) {
  const [searchQuery, setSearchQuery] = useState('');

  const filteredItems = useMemo(() => {
    if (activeTab === 'pinned') return items.filter(i => i.pinned);
    // Images tab: show ALL images (including pinned)
    if (activeTab === 'image')  return items.filter(i => i.type === 'image');

    const base = items.filter(i => !i.pinned);
    if (!searchQuery.trim()) return base;

    const words = searchQuery.toLowerCase().split(/\s+/).filter(w => w.length > 0);
    return base.filter(item => {
      const text    = (item.text || '').toLowerCase();
      const dateStr = searchableDate(item.timestamp);
      return words.every(w => text.includes(w) || dateStr.includes(w));
    });
  }, [items, activeTab, searchQuery]);

  // Counts — memoised independently so search typing doesn't recalc counts
  const counts = useMemo(() => {
    const allImages = items.filter(i => i.type === 'image');
    return {
      all:    items.filter(i => !i.pinned).length,
      pinned: items.filter(i => i.pinned).length,
      image:  allImages.length, // All images including pinned
    };
  }, [items]);

  // Stable reference — won't cause child re-renders
  const clearSearch = useCallback(() => setSearchQuery(''), []);

  return { searchQuery, setSearchQuery, clearSearch, filteredItems, counts };
}
