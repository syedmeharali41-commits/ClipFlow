import { beforeEach, describe, expect, it, vi } from 'vitest';
import { selectedClip, useStore } from './store';
import { command } from './native';
import { defaultFilters, defaultSettings, emptyCounts } from './types';
import type { Clip } from './types';
vi.mock('./native', () => ({
  native: true,
  command: vi.fn(),
  targetLabel: (value: string) => value,
}));
const item = (id: string): Clip => ({
  id,
  title: id,
  kind: 'text',
  content_text: id,
  content_html: null,
  content_rtf: null,
  image_path: null,
  thumbnail: null,
  files: [],
  hash: id,
  source_app: null,
  source_icon: null,
  source_title: null,
  width: null,
  height: null,
  size_bytes: 1,
  pinned: false,
  is_snippet: false,
  collection_id: null,
  use_count: 0,
  created_at: '2026-11-02T09:00:00Z',
  last_used_at: null,
});
beforeEach(() => {
  vi.clearAllMocks();
  useStore.setState({
    clips: [],
    total: 0,
    selectedId: null,
    filters: { ...defaultFilters },
    settings: { ...defaultSettings },
    checked: [],
    loading: false,
    notice: null,
  });
});
describe('native request ordering', () => {
  it('hydrates the runtime queue in a newly opened window and normalizes IDs', async () => {
    vi.mocked(command).mockImplementation(async (op) =>
      op === 'get_state'
        ? { settings: defaultSettings, counts: emptyCounts, collections: [], queue: [17, 99] }
        : { items: [], total: 0 },
    );
    await useStore.getState().initialize();
    expect(useStore.getState().queue).toEqual(['17', '99']);
  });
  it('preserves a selected clip outside the first page when capture refreshes history', async () => {
    useStore.setState({ clips: [item('selected')], selectedId: 'selected', selectedDetail: null });
    vi.mocked(command).mockImplementation(async (op) =>
      op === 'get_state'
        ? { settings: defaultSettings, counts: emptyCounts, collections: [] }
        : op === 'get_clip'
          ? item('selected')
          : { items: [item('new')], total: 500 },
    );
    await useStore.getState().refresh();
    expect(useStore.getState().selectedId).toBe('selected');
    expect(selectedClip(useStore.getState())?.content_text).toBe('selected');
  });
  it('ignores an old search response that arrives after the current search', async () => {
    let resolveOld!: (value: unknown) => void, resolveNew!: (value: unknown) => void;
    let calls = 0;
    vi.mocked(command).mockImplementation(async (op) => {
      if (op === 'get_state')
        return { settings: defaultSettings, counts: emptyCounts, collections: [] };
      return new Promise((resolve) => {
        if (++calls === 1) resolveOld = resolve;
        else resolveNew = resolve;
      });
    });
    const oldRequest = useStore.getState().refresh();
    useStore.setState({ filters: { ...defaultFilters, query: 'current' } });
    const newRequest = useStore.getState().refresh();
    resolveNew({ items: [item('current')], total: 1 });
    await newRequest;
    resolveOld({ items: [item('stale')], total: 1 });
    await oldRequest;
    expect(useStore.getState().clips.map((c) => c.id)).toEqual(['current']);
    expect(useStore.getState().selectedId).toBe('current');
    expect(useStore.getState().loading).toBe(false);
  });
  it('does not claim a setting was saved when native validation rejects it', async () => {
    vi.mocked(command).mockRejectedValue(new Error('Shortcut is already registered'));
    await expect(useStore.getState().saveSettings({ hotkey: 'Ctrl+Space' })).rejects.toThrow(
      'already registered',
    );
    expect(useStore.getState().settings.hotkey).toBe('Alt+V');
    expect(useStore.getState().notice?.error).toBe(true);
    expect(useStore.getState().busy).toBe(false);
  });
});
