export type ClipboardItemType = 'text' | 'html' | 'rtf' | 'image' | 'code';

export interface ClipboardItem {
  id: number;
  type: ClipboardItemType;
  preview: string;
  full_text?: string;
  file_path?: string;
  thumbnail?: string;
  char_count: number;
  word_count: number;
  file_size: number;
  source_app?: string;
  pinned: boolean;
  created_at: string;
}

export interface ClipCounts {
  all: number;
  text: number;
  image: number;
  code: number;
  pinned: number;
}

export interface StorageInfo {
  total_clips: number;
  total_images: number;
  db_size_bytes: number;
  images_size_bytes: number;
  storage_path: string;
}

export type FilterTab = 'all' | 'text' | 'image' | 'pinned' | 'code';
