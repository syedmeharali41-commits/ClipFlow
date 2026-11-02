import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App';
import { useStore } from './lib/store';
import { command } from './lib/native';
import { defaultFilters, defaultSettings, emptyCounts } from './lib/types';
import type { Clip } from './lib/types';

const mode = vi.hoisted(() => ({ quick: false }));
vi.mock('./lib/native', () => ({ native: false, demo: false, get quick() { return mode.quick; }, command: vi.fn(async () => ({})), subscribe: async () => () => {}, asset: () => undefined, windowAction: vi.fn(), targetLabel: () => 'Editor' }));
const makeClip = (id: string, title: string): Clip => ({ id, kind: 'text', title, content_text: `Content ${title}`, content_html: null, content_rtf: null, image_path: null, thumbnail: null, files: [], hash: id, source_app: 'Editor', source_icon: null, source_title: null, width: null, height: null, size_bytes: 30, pinned: false, is_snippet: false, collection_id: null, use_count: 0, created_at: '2026-11-02T09:00:00Z', last_used_at: null });
beforeEach(() => {
  vi.clearAllMocks();
  mode.quick = false;
  vi.mocked(command).mockReset().mockResolvedValue({});
  Object.defineProperty(window, 'matchMedia', { writable: true, value: vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })) });
  useStore.setState({ clips: [makeClip('1', 'First'), makeClip('2', 'Second')], selectedId: '2', total: 2, filters: { ...defaultFilters }, settings: { ...defaultSettings }, counts: { ...emptyCounts, all: 2 }, checked: [], queue: [], dialog: null, page: 'library', notice: null, collections: [], loading: false });
});
afterEach(cleanup);
describe('keyboard actions in the real library', () => {
  it('keeps the user scroll position when a loaded page appends around an unchanged selection', () => {
    render(<App />);
    const list = screen.getByRole('listbox');
    list.scrollTo = (options?: ScrollToOptions | number) => { list.scrollTop = typeof options === 'number' ? options : options?.top || 0; };
    list.focus();
    list.scrollTop = 600;
    fireEvent.scroll(list);
    act(() => useStore.setState(s => ({ clips: [...s.clips, makeClip('3', 'Next page')], total: 3 })));
    expect(list.scrollTop).toBe(600);
    act(() => useStore.getState().select('1'));
    expect(list.scrollTop).toBeLessThan(600);
  });
  it('does not paste stale rows when Enter arrives before the search debounce', async () => {
    render(<App />);
    const search = screen.getByRole('searchbox');
    fireEvent.change(search, { target: { value: 'Brand guidelines' } });
    fireEvent.keyDown(search, { key: 'Enter' });
    await act(async () => { await Promise.resolve(); await Promise.resolve(); });
    expect(vi.mocked(command).mock.calls.some(([op]) => op === 'paste_clip')).toBe(false);
    expect(useStore.getState().filters.query).toBe('Brand guidelines');
  });
  it('Alt+2 pastes the badged second row directly while another clip is queued', async () => {
    mode.quick = true;
    useStore.setState({ queue: ['1'], settings: { ...defaultSettings, sequential_paste: true } });
    render(<App />); const search = screen.getByRole('searchbox'); search.focus();
    fireEvent.keyDown(search, { key: '2', altKey: true });
    await waitFor(() => expect(command).toHaveBeenCalledWith('paste_clip', { id: '2', mode: 'original' }));
  });
  it('queued Enter retains native queue validation intent through snippet field entry', async () => {
    const snippet = { ...makeClip('1', 'Queued reply'), is_snippet: true, content_text: 'Hi {{name}}' };
    useStore.setState({ queue: ['1'], settings: { ...defaultSettings, sequential_paste: true } });
    vi.mocked(command).mockImplementation(async op => op === 'get_queue' ? { ids: [1] } : op === 'get_clip' ? snippet : {});
    render(<App />); const list = screen.getByRole('listbox'); list.focus();
    fireEvent.keyDown(list, { key: 'Enter' });
    const field = await screen.findByLabelText('name');
    fireEvent.change(field, { target: { value: 'Sara' } });
    fireEvent.click(screen.getByRole('button', { name: 'Paste snippet' }));
    await waitFor(() => expect(command).toHaveBeenCalledWith('paste_clip', { id: '1', mode: 'original', text: 'Hi Sara', expected_queue_head: '1' }));
  });
  it('never pins or deletes while the user is typing in search', () => {
    render(<App />);
    const search = screen.getByRole('searchbox', { name: 'Search clipboard' });
    search.focus(); fireEvent.keyDown(search, { key: 'p' }); fireEvent.keyDown(search, { key: 'Delete' });
    expect(command).not.toHaveBeenCalled();
  });
  it('pins the selected identity only when the clip list is focused', async () => {
    render(<App />); const list = screen.getByRole('listbox'); list.focus(); fireEvent.keyDown(list, { key: 'p' });
    await waitFor(() => expect(command).toHaveBeenCalledWith('toggle_pin', { id: '2' }));
  });
  it('leaves Enter on focused interface controls to their own activation behavior', () => {
    render(<App />);
    const settings = screen.getByRole('button', { name: 'Settings' });
    settings.focus(); fireEvent.keyDown(settings, { key: 'Enter' });
    expect(command).not.toHaveBeenCalled();
  });
  it('keeps copy and pin actions on ordinary selection while a queue is active', async () => {
    useStore.setState({ queue: ['1'], settings: { ...defaultSettings, sequential_paste: true } });
    render(<App />); const list = screen.getByRole('listbox'); list.focus();
    fireEvent.keyDown(list, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(command).toHaveBeenCalledWith('copy_clip', { id: '2' }));
    fireEvent.keyDown(list, { key: 'p' });
    await waitFor(() => expect(command).toHaveBeenCalledWith('toggle_pin', { id: '2' }));
    fireEvent.keyDown(list, { key: 'Delete' });
    await waitFor(() => expect(command).toHaveBeenCalledWith('delete_clips', { ids: ['2'] }));
  });
  it('preserves original rich content when editing only the clip title', async () => {
    useStore.setState({ clips: [{ ...makeClip('2', 'Rich clip'), content_html: '<b>Original rich content</b>' }], total: 1 });
    render(<App />); fireEvent.click(screen.getByRole('button', { name: /^Edit$/ }));
    fireEvent.change(screen.getByLabelText('Title', { exact: true }), { target: { value: 'Renamed rich clip' } });
    fireEvent.click(screen.getByRole('button', { name: /^Save$/ }));
    await waitFor(() => expect(command).toHaveBeenCalledWith('save_clip', expect.objectContaining({ id: '2', title: 'Renamed rich clip' })));
    const payload = vi.mocked(command).mock.calls.find(([op]) => op === 'save_clip')?.[1];
    expect(payload).not.toHaveProperty('content_text');
  });
  it('pastes the same selected clip after a new capture enters at the top', async () => {
    render(<App />);
    act(() => useStore.setState(s => ({ clips: [makeClip('3', 'New capture'), ...s.clips] })));
    const list = screen.getByRole('listbox'); list.focus(); fireEvent.keyDown(list, { key: 'Enter' });
    await waitFor(() => expect(command).toHaveBeenCalledWith('paste_clip', { id: '2', mode: 'original' }));
  });
  it('expands a snippet before copy and never sends unfinished fields', async () => {
    useStore.setState({ clips: [{ ...makeClip('2', 'Reply'), is_snippet: true, content_text: 'Hello {{name}}!' }], total: 1 });
    render(<App />); fireEvent.click(screen.getByRole('button', { name: /^Copy$/ }));
    const field = await screen.findByLabelText('name');
    expect(command).not.toHaveBeenCalled();
    fireEvent.change(field, { target: { value: 'Sara' } }); fireEvent.click(screen.getByRole('button', { name: 'Copy snippet' }));
    await waitFor(() => expect(command).toHaveBeenCalledWith('copy_clip', { id: '2', text: 'Hello Sara!' }));
  });
});
