import React, { useState, useEffect, useCallback } from 'react';
import { Header } from './components/Header';
import { SearchBar } from './components/SearchBar';
import { Tabs } from './components/Tabs';
import { ClipboardItemCard } from './components/ClipboardItem';
import { StorageModal } from './components/StorageModal';
import { ClipDetailsModal } from './components/ClipDetailsModal';
import { Toast } from './components/Toast';
import {
  getClips,
  getClipCounts,
  pasteClip,
  copyClip,
  togglePinClip,
  deleteClip,
  clearAllClips,
  openFolder,
  hideWindow,
  getStorageInfo,
  onClipboardChanged,
  onCountsChanged,
  onWindowShow,
} from './utils/tauriApi';
import type { ClipboardItem, FilterTab, StorageInfo, ClipCounts } from './types/clipboard';
import './App.css';

export function App() {
  const [clips, setClips] = useState<ClipboardItem[]>([]);
  const [search, setSearch] = useState('');
  const [tab, setTab] = useState<FilterTab>('all');
  const [counts, setCounts] = useState<ClipCounts>({
    all: 0,
    text: 0,
    image: 0,
    code: 0,
    pinned: 0,
  });
  const [focusedIndex, setFocusedIndex] = useState(0);
  const [toast, setToast] = useState<{ message: string; type?: 'success' | 'error' } | null>(null);
  const [isStorageOpen, setIsStorageOpen] = useState(false);
  const [storageInfo, setStorageInfo] = useState<StorageInfo | null>(null);
  const [selectedDetailItem, setSelectedDetailItem] = useState<ClipboardItem | null>(null);

  const showToast = useCallback((message: string, type: 'success' | 'error' = 'success') => {
    setToast({ message, type });
    setTimeout(() => setToast(null), 2500);
  }, []);

  const refreshCounts = useCallback(async () => {
    try {
      const c = await getClipCounts();
      setCounts(c);
    } catch (e) {
      console.error('Failed to get counts:', e);
    }
  }, []);

  const fetchClips = useCallback(async () => {
    try {
      const items = await getClips(search, tab);
      setClips(items);
      setFocusedIndex(0);
      refreshCounts();
    } catch (e) {
      console.error('Failed to fetch clips:', e);
    }
  }, [search, tab, refreshCounts]);

  useEffect(() => {
    fetchClips();
  }, [fetchClips]);

  // Listen for background clipboard changes
  useEffect(() => {
    const unsubClip = onClipboardChanged((newItem) => {
      setClips((prev) => [newItem, ...prev.filter((c) => c.id !== newItem.id)]);
      refreshCounts();
      showToast(newItem.type === 'image' ? 'Image copied!' : 'Copied to ClipFlow!', 'success');
    });

    const unsubCounts = onCountsChanged((newCounts) => {
      setCounts(newCounts);
    });

    return () => {
      unsubClip();
      unsubCounts();
    };
  }, [refreshCounts, showToast]);

  // Listen for window activation (Alt+V)
  useEffect(() => {
    const unsub = onWindowShow(() => {
      setSearch('');
      setTab('all');
      setSelectedDetailItem(null);
      fetchClips();
    });
    return unsub;
  }, [fetchClips]);

  // Auto-hide when user clicks anywhere outside (blur) or presses Escape
  useEffect(() => {
    const isAnyModalOpen = isStorageOpen || selectedDetailItem !== null;

    const handleBlur = () => {
      if (!isAnyModalOpen) {
        hideWindow();
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (selectedDetailItem !== null) {
          setSelectedDetailItem(null);
        } else if (isStorageOpen) {
          setIsStorageOpen(false);
        } else if (search) {
          setSearch('');
        } else {
          hideWindow();
        }
        return;
      }

      if (isAnyModalOpen) return;

      const isInputActive = document.activeElement?.tagName === 'INPUT';
      const focusedItem = clips[focusedIndex];

      // Quick Paste via number keys 1-9
      if (!isInputActive || e.altKey) {
        const num = parseInt(e.key, 10);
        if (!isNaN(num) && num >= 1 && num <= 9) {
          const item = clips[num - 1];
          if (item) {
            e.preventDefault();
            handlePaste(item);
            return;
          }
        }
      }

      // Keyboard navigation
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        setFocusedIndex((prev) => Math.min(prev + 1, clips.length - 1));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        setFocusedIndex((prev) => Math.max(prev - 1, 0));
      } else if (e.key === 'Enter') {
        if (focusedItem) {
          e.preventDefault();
          handlePaste(focusedItem);
        }
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'i') {
        if (focusedItem) {
          e.preventDefault();
          setSelectedDetailItem(focusedItem);
        }
      }
    };

    window.addEventListener('blur', handleBlur);
    window.addEventListener('keydown', handleKeyDown);

    return () => {
      window.removeEventListener('blur', handleBlur);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [clips, focusedIndex, isStorageOpen, selectedDetailItem, search]);

  const handlePaste = async (item: ClipboardItem) => {
    try {
      await pasteClip(item.id);
      showToast('Pasted!', 'success');
    } catch {
      showToast('Failed to paste', 'error');
    }
  };

  const handleCopy = async (item: ClipboardItem) => {
    try {
      await copyClip(item.id);
      showToast('Copied to clipboard', 'success');
    } catch {
      showToast('Failed to copy', 'error');
    }
  };

  const handleTogglePin = async (id: number) => {
    try {
      const isPinned = await togglePinClip(id);
      setClips((prev) =>
        prev.map((c) => (c.id === id ? { ...c, pinned: isPinned } : c))
      );
      if (selectedDetailItem && selectedDetailItem.id === id) {
        setSelectedDetailItem((prev) => prev ? { ...prev, pinned: isPinned } : null);
      }
      refreshCounts();
      showToast(isPinned ? 'Pinned to top' : 'Unpinned', 'success');
    } catch {
      showToast('Pin failed', 'error');
    }
  };

  const handleDelete = async (id: number) => {
    try {
      await deleteClip(id);
      setClips((prev) => prev.filter((c) => c.id !== id));
      if (selectedDetailItem && selectedDetailItem.id === id) {
        setSelectedDetailItem(null);
      }
      refreshCounts();
      showToast('Deleted', 'success');
    } catch {
      showToast('Delete failed', 'error');
    }
  };

  const handleOpenStorage = async () => {
    try {
      const info = await getStorageInfo();
      setStorageInfo(info);
      setIsStorageOpen(true);
    } catch (e) {
      console.error(e);
    }
  };

  const handleClearHistory = async () => {
    if (confirm('Clear all unpinned clipboard history?')) {
      try {
        await clearAllClips();
        fetchClips();
        showToast('History cleared', 'success');
      } catch {
        showToast('Failed to clear', 'error');
      }
    }
  };

  return (
    <div className="app">
      <Header
        onOpenStorage={handleOpenStorage}
        onClearHistory={handleClearHistory}
      />

      <SearchBar
        value={search}
        onChange={setSearch}
        onClear={() => setSearch('')}
      />

      <Tabs
        activeTab={tab}
        onTabChange={setTab}
        counts={counts}
      />

      <div className="items-list">
        {clips.length === 0 ? (
          <div className="empty-state">
            <span className="empty-icon">📋</span>
            <p className="empty-title">No clips found</p>
            <p className="empty-subtitle">
              Copy any text, code, or image to store it permanently in ClipFlow.
            </p>
          </div>
        ) : (
          clips.map((item, idx) => (
            <ClipboardItemCard
              key={item.id}
              item={item}
              index={idx}
              isFocused={focusedIndex === idx}
              onPaste={handlePaste}
              onCopy={handleCopy}
              onTogglePin={handleTogglePin}
              onDelete={handleDelete}
              onOpenDetails={(it) => setSelectedDetailItem(it)}
              onOpenFolder={(path) => openFolder(path)}
            />
          ))
        )}
      </div>

      {/* Clip Detailed Info Modal */}
      <ClipDetailsModal
        item={selectedDetailItem}
        isOpen={selectedDetailItem !== null}
        onClose={() => setSelectedDetailItem(null)}
        onPaste={handlePaste}
        onCopy={handleCopy}
        onTogglePin={handleTogglePin}
        onOpenFolder={(path) => openFolder(path)}
      />

      {/* Lifetime Storage Modal */}
      <StorageModal
        info={storageInfo}
        isOpen={isStorageOpen}
        onClose={() => setIsStorageOpen(false)}
        onOpenFolder={() => openFolder()}
        onClearUnpinned={handleClearHistory}
      />

      <Toast message={toast?.message || null} type={toast?.type} />
    </div>
  );
}

export default App;
