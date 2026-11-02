import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { ClipboardItem, StorageInfo, FilterTab, ClipCounts } from '../types/clipboard';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const mockClips: ClipboardItem[] = [
  {
    id: 1,
    type: 'text',
    preview: 'Welcome to ClipFlow! High-performance smart clipboard manager.',
    full_text: 'Welcome to ClipFlow! High-performance smart clipboard manager.',
    char_count: 63,
    word_count: 7,
    file_size: 63,
    source_app: 'Chrome',
    pinned: true,
    created_at: new Date().toISOString(),
  },
  {
    id: 2,
    type: 'code',
    preview: 'const [items, setItems] = useState<ClipboardItem[]>([]);',
    full_text: 'const [items, setItems] = useState<ClipboardItem[]>([]);',
    char_count: 56,
    word_count: 5,
    file_size: 56,
    source_app: 'VS Code',
    pinned: false,
    created_at: new Date(Date.now() - 120000).toISOString(),
  },
];

export async function getClips(query: string = '', filter: FilterTab = 'all'): Promise<ClipboardItem[]> {
  if (!isTauri) {
    return mockClips.filter(item => {
      if (filter === 'image' && item.type !== 'image') return false;
      if (filter === 'pinned' && !item.pinned) return false;
      if (filter === 'text' && item.type !== 'text') return false;
      if (filter === 'code' && item.type !== 'code') return false;
      if (query && !item.preview.toLowerCase().includes(query.toLowerCase())) return false;
      return true;
    });
  }
  return await invoke<ClipboardItem[]>('get_clips', { query, filterType: filter });
}

export async function getClipCounts(): Promise<ClipCounts> {
  if (!isTauri) {
    return {
      all: mockClips.length,
      text: mockClips.filter(c => c.type === 'text').length,
      image: mockClips.filter(c => c.type === 'image').length,
      code: mockClips.filter(c => c.type === 'code').length,
      pinned: mockClips.filter(c => c.pinned).length,
    };
  }
  return await invoke<ClipCounts>('get_clip_counts');
}

export async function pasteClip(id: number): Promise<void> {
  if (!isTauri) return;
  await invoke('paste_clip', { id });
}

export async function copyClip(id: number): Promise<void> {
  if (!isTauri) return;
  await invoke('copy_clip', { id });
}

export async function togglePinClip(id: number): Promise<boolean> {
  if (!isTauri) return false;
  return await invoke<boolean>('toggle_pin_clip', { id });
}

export async function deleteClip(id: number): Promise<void> {
  if (!isTauri) return;
  await invoke('delete_clip', { id });
}

export async function clearAllClips(): Promise<void> {
  if (!isTauri) return;
  await invoke('clear_all_clips');
}

export async function openFolder(path?: string): Promise<void> {
  if (!isTauri) return;
  await invoke('open_folder', { path });
}

export async function hideWindow(): Promise<void> {
  if (!isTauri) return;
  await invoke('hide_window');
}

export async function getStorageInfo(): Promise<StorageInfo> {
  if (!isTauri) {
    return {
      total_clips: 2,
      total_images: 0,
      db_size_bytes: 12288,
      images_size_bytes: 0,
      storage_path: 'C:\\Users\\Mehar Ali\\AppData\\Local\\ClipFlow\\',
    };
  }
  return await invoke<StorageInfo>('get_storage_info');
}

export function onClipboardChanged(callback: (item: ClipboardItem) => void) {
  if (!isTauri) return () => {};
  const unlistenPromise = listen<ClipboardItem>('clipboard-changed', (event) => {
    callback(event.payload);
  });
  return () => {
    unlistenPromise.then(fn => fn());
  };
}

export function onCountsChanged(callback: (counts: ClipCounts) => void) {
  if (!isTauri) return () => {};
  const unlistenPromise = listen<ClipCounts>('counts-changed', (event) => {
    callback(event.payload);
  });
  return () => {
    unlistenPromise.then(fn => fn());
  };
}

export function onWindowShow(callback: () => void) {
  if (!isTauri) return () => {};
  const unlistenPromise = listen('window-show', () => {
    callback();
  });
  return () => {
    unlistenPromise.then(fn => fn());
  };
}
