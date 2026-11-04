export type Kind = 'all' | 'text' | 'image' | 'link' | 'code' | 'files';
export type View = 'all' | 'pinned' | 'snippets';
export type PasteMode = 'original' | 'plain' | 'enter';
export interface Clip {
  id: string;
  kind: Exclude<Kind, 'all'>;
  title: string;
  content_text: string | null;
  content_html: string | null;
  content_rtf: string | null;
  image_path: string | null;
  thumbnail: string | null;
  files: string[];
  hash: string;
  source_app: string | null;
  source_icon: string | null;
  source_title: string | null;
  width: number | null;
  link_icon?: string | null;
  height: number | null;
  size_bytes: number;
  pinned: boolean;
  is_snippet: boolean;
  collection_id: string | null;
  use_count: number;
  created_at: string;
  last_used_at: string | null;
}
export interface Collection {
  id: string;
  name: string;
  icon: string | null;
  color: string | null;
  sort: number;
}
export interface Settings {
  theme: 'system' | 'dark' | 'light';
  density: 'comfortable' | 'compact';
  font_size: number;
  hotkey: string;
  auto_start: boolean;
  start_minimized: boolean;
  close_to_tray: boolean;
  paused: boolean;
  max_items: number;
  retention_days: number;
  max_item_mb: number;
  ignored_apps: string[];
  ignore_patterns: string[];
  skip_sensitive: boolean;
  link_metadata: boolean;
  sequential_paste: boolean;
  updater_endpoint: string;
  updater_pubkey: string;
}
export const defaultSettings: Settings = {
  theme: 'dark',
  density: 'comfortable',
  font_size: 14,
  hotkey: 'Alt+V',
  auto_start: false,
  start_minimized: true,
  close_to_tray: true,
  paused: false,
  max_items: 10000,
  retention_days: 0,
  max_item_mb: 20,
  ignored_apps: ['1Password.exe', 'Bitwarden.exe', 'KeePass.exe', 'LastPass.exe'],
  ignore_patterns: [],
  skip_sensitive: true,
  link_metadata: false,
  sequential_paste: false,
  updater_endpoint: '',
  updater_pubkey: '',
};
export type Counts = Record<Kind | 'pinned' | 'snippets', number>;
export const emptyCounts: Counts = {
  all: 0,
  text: 0,
  image: 0,
  link: 0,
  code: 0,
  files: 0,
  pinned: 0,
  snippets: 0,
};
export interface Filters {
  query: string;
  kind: Kind;
  view: View;
  collection_id: string | null;
  source_app: string;
  from: string;
  to: string;
  sort: 'newest' | 'oldest' | 'most_used';
}
export const defaultFilters: Filters = {
  query: '',
  kind: 'all',
  view: 'all',
  collection_id: null,
  source_app: '',
  from: '',
  to: '',
  sort: 'newest',
};
export type Dialog =
  | { type: 'edit' | 'rename' | 'snippet'; clip?: Clip }
  | { type: 'collection'; collection?: Collection }
  | { type: 'delete-collection'; collection: Collection }
  | { type: 'merge'; ids: string[] }
  | { type: 'template'; clip: Clip; action: 'copy' | PasteMode; expectedQueueHead?: string }
  | { type: 'zoom'; clip: Clip }
  | { type: 'confirm-clear' }
  | null;
export interface Encryption {
  available: boolean;
  enabled: boolean;
  scope: string;
}
export interface Target {
  name: string;
  title?: string;
  icon?: string | null;
  available?: boolean;
}
export interface NativeState {
  settings: Partial<Settings>;
  counts: Counts;
  collections: Collection[];
  target_app?: string | Target;
  capture_paused?: boolean;
  encryption?: Encryption;
  native_error?: string | null;
  queue?: (string | number)[];
  direct_shortcuts?: number[];
}
