import { beforeEach, describe, expect, it, vi } from 'vitest';
import { performClip, performPaste } from './actions';
import { command } from './native';
import { useStore } from './store';
import { defaultSettings } from './types';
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
    clips: [item('10')],
    selectedId: '10',
    queue: ['99'],
    settings: { ...defaultSettings, sequential_paste: true },
    notice: null,
    dialog: null,
  });
});
describe('shared sequential paste', () => {
  it('resolves the native queue head even when it is outside the current filtered page', async () => {
    vi.mocked(command).mockImplementation(async (op, payload) =>
      op === 'get_queue' ? { ids: [99] } : op === 'get_clip' ? item(String(payload?.id)) : {},
    );
    await performPaste(item('10'), 'plain');
    expect(command).toHaveBeenCalledWith('get_clip', { id: '99' });
    expect(command).toHaveBeenCalledWith('paste_clip', {
      id: '99',
      mode: 'plain',
      expected_queue_head: '99',
    });
    expect(useStore.getState().queue).toEqual(['99']);
    expect(vi.mocked(command).mock.calls.some(([op]) => op === 'set_queue')).toBe(false);
  });
  it('reports a missing queue head and never substitutes the selected clip', async () => {
    vi.mocked(command).mockImplementation(async (op) => {
      if (op === 'get_queue') return { ids: [99] };
      if (op === 'get_clip') throw new Error('Clip not found');
      return {};
    });
    await expect(performPaste(item('10'), 'original')).rejects.toThrow();
    expect(vi.mocked(command).mock.calls.some(([op]) => op === 'paste_clip')).toBe(false);
    expect(useStore.getState().notice?.error).toBe(true);
  });
  it('copy uses the selected identity and never pops the shared queue', async () => {
    vi.mocked(command).mockResolvedValue({});
    await performClip(item('10'), 'copy');
    expect(command).toHaveBeenCalledWith('copy_clip', { id: '10' });
    expect(useStore.getState().queue).toEqual(['99']);
  });
  it('waits for an in-flight queue write before dispatching the next paste', async () => {
    let finishWrite!: () => void;
    vi.mocked(command).mockImplementation(async (op, payload) => {
      if (op === 'set_queue')
        return new Promise<void>((resolve) => {
          finishWrite = resolve;
        });
      if (op === 'get_queue') return { ids: [99] };
      if (op === 'get_clip') return item(String(payload?.id));
      return {};
    });
    const writing = useStore.getState().setQueue(['99']);
    const pasting = performPaste(item('10'), 'original');
    await Promise.resolve();
    await Promise.resolve();
    expect(vi.mocked(command).mock.calls.some(([op]) => op === 'paste_clip')).toBe(false);
    finishWrite();
    await writing;
    await pasting;
    expect(command).toHaveBeenCalledWith('paste_clip', {
      id: '99',
      mode: 'original',
      expected_queue_head: '99',
    });
  });
  it('direct paste keeps its explicit clip and carries no queue consumption intent', async () => {
    vi.mocked(command).mockResolvedValue({});
    await performClip(item('10'), 'original');
    expect(command).toHaveBeenCalledWith('paste_clip', { id: '10', mode: 'original' });
    expect(vi.mocked(command).mock.calls.some(([op]) => op === 'get_queue')).toBe(false);
  });
});
