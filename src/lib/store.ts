import { create } from 'zustand';
import { command, native, targetLabel } from './native';
import { queueIds, searchPayload, stableSelection } from './behavior';
import { defaultFilters, defaultSettings, emptyCounts } from './types';
import type {
  Clip,
  Collection,
  Counts,
  Dialog,
  Encryption,
  Filters,
  NativeState,
  Settings,
} from './types';

interface Notice {
  id: number;
  text: string;
  error?: boolean;
  undo?: string[];
}
interface State {
  directShortcuts: number[];
  clips: Clip[];
  total: number;
  selectedId: string | null;
  selectedDetail: Clip | null;
  checked: string[];
  filters: Filters;
  settings: Settings;
  counts: Counts;
  collections: Collection[];
  target: string;
  paused: boolean;
  loading: boolean;
  loadingMore: boolean;
  initialized: boolean;
  page: 'library' | 'settings' | 'privacy';
  notice: Notice | null;
  dialog: Dialog;
  queue: string[];
  group: boolean;
  busy: boolean;
  encryption: Encryption | null;
  nativeError: string | null;
  queuePending: boolean;
  initialize: () => Promise<void>;
  refresh: () => Promise<void>;
  loadMore: () => Promise<void>;
  setFilters: (filters: Partial<Filters>) => void;
  select: (id: string) => void;
  check: (id: string) => void;
  setChecked: (ids: string[]) => void;
  setPage: (page: State['page']) => void;
  setDialog: (dialog: Dialog) => void;
  notify: (text: string, error?: boolean, undo?: string[]) => void;
  clearNotice: () => void;
  mutate: (op: string, payload?: Record<string, unknown>) => Promise<unknown>;
  saveSettings: (settings: Partial<Settings>) => Promise<void>;
  remove: (ids: string[]) => Promise<void>;
  undo: (ids: string[]) => Promise<void>;
  setPaused: (paused: boolean) => Promise<void>;
  setTarget: (target: string) => void;
  setQueue: (ids: string[]) => Promise<void>;
  syncQueue: (ids: (string | number)[]) => void;
  waitForQueue: () => Promise<void>;
  setGroup: (group: boolean) => void;
}
let queryVersion = 0;
let noticeId = 0;
let queueWrites = Promise.resolve();
let queueWriteVersion = 0;
let queueRevision = 0;
export const useStore = create<State>((set, get) => ({
  directShortcuts: [],
  clips: [],
  total: 0,
  selectedId: null,
  selectedDetail: null,
  checked: [],
  filters: defaultFilters,
  settings: defaultSettings,
  counts: emptyCounts,
  collections: [],
  target: 'previous app',
  paused: false,
  loading: false,
  loadingMore: false,
  initialized: false,
  page: 'library',
  notice: null,
  dialog: null,
  queue: [],
  group: true,
  busy: false,
  encryption: null,
  nativeError: null,
  queuePending: false,
  initialize: async () => {
    if (!native) {
      set({ initialized: true });
      return;
    }
    try {
      await get().refresh();
    } catch (error) {
      get().notify(String(error), true);
    }
    set({ initialized: true });
  },
  refresh: async () => {
    if (!native) return;
    const version = ++queryVersion;
    const queueVersion = queueRevision;
    set({ loading: true });
    try {
      const [state, result] = await Promise.all([
        command<NativeState>('get_state'),
        command<{ items: Clip[]; total: number }>(
          'list_clips',
          searchPayload({ ...get().filters }),
        ),
      ]);
      if (version !== queryVersion) return;
      const ids = result.items.map((clip) => clip.id);
      const selectedId = get().selectedId;
      let preserved: Clip | null = null;
      if (selectedId && !ids.includes(selectedId)) {
        try {
          preserved = await command<Clip>('get_clip', { id: selectedId });
        } catch {
          /* Deleted clips fall back to the first remaining result. */
        }
      }
      if (version !== queryVersion) return;
      set((s) => ({
        clips: result.items,
        total: result.total,
        selectedId:
          s.selectedId === selectedId && preserved
            ? selectedId
            : stableSelection(ids, s.selectedId),
        selectedDetail: s.selectedId === selectedId && preserved ? preserved : null,
        checked: s.checked,
        settings: { ...defaultSettings, ...state.settings },
        counts: { ...emptyCounts, ...state.counts },
        collections: state.collections,
        target: state.target_app ? targetLabel(state.target_app) : s.target,
        encryption: state.encryption || null,
        nativeError: state.native_error || null,
        directShortcuts: state.direct_shortcuts || [],
        queue: queueRevision === queueVersion && state.queue ? state.queue.map(String) : s.queue,
        paused: state.capture_paused ?? state.settings.paused ?? false,
      }));
    } finally {
      if (version === queryVersion) set({ loading: false });
    }
  },
  loadMore: async () => {
    const state = get();
    if (state.loading || state.loadingMore || state.clips.length >= state.total) return;
    const version = queryVersion;
    set({ loadingMore: true });
    try {
      const result = await command<{ items: Clip[]; total: number }>(
        'list_clips',
        searchPayload({ ...state.filters }, state.clips.length),
      );
      if (version === queryVersion)
        set((s) => ({
          clips: [
            ...s.clips,
            ...result.items.filter((c) => !s.clips.some((old) => old.id === c.id)),
          ],
          total: result.total,
        }));
    } catch (error) {
      get().notify(String(error), true);
    } finally {
      set({ loadingMore: false });
    }
  },
  setFilters: (filters) => {
    set((s) => ({
      filters: { ...s.filters, ...filters },
      checked: [],
      selectedId: null,
      selectedDetail: null,
    }));
    void get()
      .refresh()
      .catch((error) => get().notify(String(error), true));
  },
  select: (selectedId) => set({ selectedId, selectedDetail: null }),
  check: (id) =>
    set((s) => ({
      checked: s.checked.includes(id) ? s.checked.filter((v) => v !== id) : [...s.checked, id],
    })),
  setChecked: (checked) => set({ checked }),
  setPage: (page) => set({ page }),
  setDialog: (dialog) => set({ dialog }),
  notify: (text, error, undo) =>
    set({ notice: { id: ++noticeId, text: text.replace(/^Error:\s*/, ''), error, undo } }),
  clearNotice: () => set({ notice: null }),
  mutate: async (op, payload = {}) => {
    try {
      const result = await command(op, payload);
      await get().refresh();
      return result;
    } catch (error) {
      get().notify(String(error), true);
      throw error;
    }
  },
  saveSettings: async (patch) => {
    set({ busy: true });
    try {
      await get().mutate('save_settings', { settings: { ...get().settings, ...patch } });
      get().notify('Settings saved');
    } finally {
      set({ busy: false });
    }
  },
  remove: async (ids) => {
    if (!ids.length) return;
    await get().mutate('delete_clips', { ids });
    set({ checked: [] });
    get().notify(`${ids.length === 1 ? 'Clip' : `${ids.length} clips`} deleted`, false, ids);
  },
  undo: async (ids) => {
    await get().mutate('undo_delete', { ids });
    get().notify('Clips restored');
  },
  setPaused: async (paused) => {
    await get().mutate('pause_capture', { paused });
    set({ paused });
    get().notify(paused ? 'Capture paused' : 'Capture resumed');
  },
  setTarget: (target) => set({ target }),
  syncQueue: (queue) => {
    ++queueRevision;
    set({ queue: queue.map(String) });
  },
  setQueue: (ids) => {
    const version = ++queueWriteVersion;
    set({ queuePending: true });
    queueWrites = queueWrites
      .catch(() => {})
      .then(async () => {
        await command('set_queue', { ids: [...ids] });
        get().syncQueue(queueIds(await command('get_queue')));
      })
      .catch((error) => {
        get().notify(String(error), true);
        throw error;
      })
      .finally(() => {
        if (version === queueWriteVersion) set({ queuePending: false });
      });
    return queueWrites;
  },
  waitForQueue: () => queueWrites,
  setGroup: (group) => set({ group }),
}));

export const selectedClip = (state: State) =>
  state.clips.find((clip) => clip.id === state.selectedId) ||
  (state.selectedDetail?.id === state.selectedId ? state.selectedDetail : undefined);
export function report(promise: Promise<unknown>) {
  void promise.catch((error) => useStore.getState().notify(String(error), true));
}
