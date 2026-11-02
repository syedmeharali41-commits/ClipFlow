// ─── React hook: useClipboard — God Level ────────────────────────────────────
// Optimistic updates: UI responds instantly, IPC syncs in background.
import { useState, useEffect, useCallback, type MouseEvent } from 'react';
import type { ClipboardItem } from '../types/clipboard';

export function useClipboard() {
  const [items, setItems]       = useState<ClipboardItem[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError]       = useState('');

  useEffect(() => {
    if (!window.electronAPI) {
      setError('Electron API not available.');
      setIsLoading(false);
      return;
    }

    // Safety net: never freeze on loading screen if IPC hangs
    const timeout = setTimeout(() => {
      setError('Failed to connect to clipboard service.');
      setIsLoading(false);
    }, 5000);

    window.electronAPI.getClipboardHistory()
      .then(history => setItems(history || []))
      .catch(() => setError('Failed to load clipboard history'))
      .finally(() => { clearTimeout(timeout); setIsLoading(false); });

    // Live push from main process when clipboard changes
    const unsub = window.electronAPI.onClipboardUpdated((_event, newItem) => {
      if (!newItem) return;
      setItems(prev => {
        // Use hash for image comparison (base64 strings can be large)
        const hashImage = (img: string) => img ? img.substring(0, 50) + '|' + img.length : '';
        const filtered = prev.filter(i => {
          if (newItem.type === 'image') return hashImage(i.image) !== hashImage(newItem.image);
          if (newItem.type === 'html')  return i.html !== newItem.html;
          return i.text !== newItem.text;
        });
        return [newItem, ...filtered];
      });
    });

    return () => { clearTimeout(timeout); if (unsub) unsub(); };
  }, []);

  const pasteItem = useCallback((item: ClipboardItem) => {
    window.electronAPI.pasteItem(item);
  }, []);

  // ── Optimistic delete: remove instantly, sync DB in background ──────────────
  const deleteItem = useCallback(async (e: MouseEvent, id: number) => {
    e.stopPropagation();
    if (!window.electronAPI) return;

    setItems(prev => prev.filter(i => i.id !== id)); // instant UI
    try {
      const updated = await window.electronAPI.deleteClipboardItem(id);
      if (updated) setItems(updated); // authoritative sync
    } catch (_) {}
  }, []);

  // ── Optimistic pin: flip + reorder instantly, sync DB in background ─────────
  const togglePin = useCallback(async (e: MouseEvent, id: number) => {
    e.stopPropagation();
    if (!window.electronAPI) return;

    // Instant reorder: pinned items float to top
    setItems(prev => {
      const toggled = prev.map(i => i.id === id ? { ...i, pinned: !i.pinned } : i);
      return [
        ...toggled.filter(i => i.pinned),
        ...toggled.filter(i => !i.pinned),
      ];
    });
    try {
      const updated = await window.electronAPI.togglePinClipboardItem(id);
      if (updated) setItems(updated); // authoritative sync
    } catch (_) {}
  }, []);

  const importItems = useCallback((imported: ClipboardItem[]) => {
    setItems(imported);
  }, []);

  // Stats refresh callback — call after delete/clear actions
  const refreshItems = useCallback(async () => {
    if (!window.electronAPI) return;
    try {
      const history = await window.electronAPI.getClipboardHistory();
      setItems(history || []);
      return history;
    } catch (_) {}
  }, []);

  return { items, isLoading, error, pasteItem, deleteItem, togglePin, importItems, refreshItems };
}
