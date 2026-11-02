// ─── React hook: useKeyboard — God Level ─────────────────────────────────────
// Uses refs so the keydown listener is added ONCE and never re-attached.
// Previously re-attached on every focusedIndex change (every mouse hover!) — now O(1).
import { useState, useEffect, useRef, useCallback } from 'react';
import type { ClipboardItem } from '../types/clipboard';

export function useKeyboard(
  filteredItems: ClipboardItem[],
  onPaste: (item: ClipboardItem) => void
) {
  const [focusedIndex, setFocusedIndex] = useState(0);

  // Refs: always current without triggering re-attachment
  const focusedRef = useRef(focusedIndex);
  const itemsRef   = useRef(filteredItems);
  const pasteRef   = useRef(onPaste);

  // Sync refs in render — always current before any event fires
  focusedRef.current = focusedIndex;
  itemsRef.current   = filteredItems;
  pasteRef.current   = onPaste;

  // Reset to top when list size changes (tab switch / search)
  useEffect(() => { setFocusedIndex(0); }, [filteredItems.length]);

  // ── Single stable listener — attached once, never torn down ───────────────
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const items = itemsRef.current;
      const len   = items.length || 1;

      switch (e.key) {
        case 'ArrowDown':
          e.preventDefault();
          setFocusedIndex(p => (p + 1) % len);
          break;
        case 'ArrowUp':
          e.preventDefault();
          setFocusedIndex(p => (p - 1 + len) % len);
          break;
        case 'Enter': {
          const item = items[focusedRef.current];
          if (item) pasteRef.current(item);
          break;
        }
        case 'Escape':
          window.electronAPI?.hideWindow();
          break;
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []); // ← empty: listener is stable forever

  return { focusedIndex, setFocusedIndex };
}
