// Explicit development-only design fixture, lazy-loaded only by native.ts with ?demo=1.
import { defaultSettings } from './types';
import type { Clip, Collection } from './types';
let collections: Collection[] = [{ id: 'client', name: 'Client replies', icon: null, color: null, sort: 0 }, { id: 'design', name: 'Design assets', icon: null, color: null, sort: 1 }, { id: 'code', name: 'Code snippets', icon: null, color: null, sort: 2 }];
const image = 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="240" height="160" viewBox="0 0 240 160"><defs><linearGradient id="b" x2="1" y2="1"><stop stop-color="#e0dfcc"/><stop offset="1" stop-color="#b8c1a6"/></linearGradient></defs><rect width="240" height="160" fill="url(#b)"/><ellipse cx="115" cy="143" rx="91" ry="8" fill="#6f785d" opacity=".2"/><rect x="38" y="72" width="62" height="69" rx="8" fill="#526a42"/><rect x="40" y="64" width="58" height="15" rx="4" fill="#233625"/><text x="69" y="111" text-anchor="middle" fill="#e9e9cb" font-size="11" font-family="serif">LUMA</text><rect x="119" y="30" width="66" height="111" rx="2" fill="#a8b58c"/><text x="152" y="81" text-anchor="middle" fill="#edf0da" font-size="14" font-family="serif">LUMA</text><path d="M155 139v-40m0 5q-28-12-24-33 28 1 24 33m0 13q29-10 29-34-29 1-29 34" fill="#6d8153" stroke="#5b7249" stroke-width="2"/></svg>');
const now = Date.now();
function clip(id: string, title: string, text: string, kind: Clip['kind'], minutes: number, patch: Partial<Clip> = {}): Clip {
  return { id, title, content_text: text, kind, content_html: null, content_rtf: null, image_path: null, thumbnail: null, files: [], hash: id, source_app: 'Chrome', source_icon: null, source_title: null, width: null, height: null, size_bytes: text.length, pinned: false, is_snippet: false, collection_id: null, use_count: 0, created_at: new Date(now - minutes * 60000).toISOString(), last_used_at: null, ...patch };
}
let clips = [
  clip('handoff', 'Project handoff reply', 'Hi Sara,\n\nThe packaging files are ready for review. I have included the print-ready artwork, dielines, and a preview mockup.\n\nPlease send any final changes by Thursday.\n\nThanks,\nAli', 'text', 2, { pinned: true, collection_id: 'client' }),
  clip('image', 'Packaging moodboard', '', 'image', 8, { source_app: 'Figma', collection_id: 'design', image_path: image, thumbnail: image, width: 2400, height: 1600, size_bytes: 2860000 }),
  clip('link', 'Brand guidelines', 'https://luma.studio/brand-guidelines', 'link', 12),
  clip('tokens', 'Color tokens', 'const colors = {\n  primary: "#285C43",\n  background: "#F3F1EA",\n  text: "#1B1F1D"\n};', 'code', 23, { source_app: 'VS Code', collection_id: 'code' }),
  clip('revision', 'Revision checklist', '□ Update packaging copy\n□ Review dielines\n□ Export print-ready artwork\n□ Send preview mockups', 'text', 1440),
  clip('invoice', 'Invoice template', 'Hi {{name}},\n\nPlease find invoice {{number}} for our design services.\n\nThank you,\nAli', 'text', 1500, { is_snippet: true, collection_id: 'client' }),
];
let deleted: Clip[] = [];
let queue: string[] = [];
let settings = { ...defaultSettings, theme: (new URLSearchParams(location.search).get('theme') === 'dark' ? 'dark' : 'light') as 'dark' | 'light' };
export async function demoCommand(op: string, payload: Record<string, unknown>): Promise<unknown> {
  switch (op) {
    case 'get_state': return { settings, collections, queue, counts: { all: clips.length, pinned: clips.filter(c => c.pinned).length, snippets: clips.filter(c => c.is_snippet).length, ...Object.fromEntries(['text', 'image', 'link', 'code', 'files'].map(k => [k, clips.filter(c => c.kind === k).length])) }, target_app: 'Chrome', capture_paused: settings.paused };
    case 'get_queue': return { ids: queue };
    case 'set_queue': queue = (payload.ids as string[]).map(String); return { ids: queue };
    case 'list_clips': { let items = clips.filter(c => (!payload.query || `${c.title} ${c.content_text} ${c.source_app}`.toLowerCase().includes(String(payload.query).toLowerCase())) && (!payload.kind || payload.kind === 'all' || c.kind === payload.kind) && (payload.view !== 'pinned' || c.pinned) && (payload.view !== 'snippets' || c.is_snippet) && (!payload.collection_id || c.collection_id === payload.collection_id) && (!payload.source_app || c.source_app?.toLowerCase().includes(String(payload.source_app).toLowerCase())) && (!payload.from || c.created_at >= payload.from) && (!payload.to || c.created_at.slice(0, 10) <= String(payload.to))); items = items.sort((a, b) => payload.sort === 'oldest' ? a.created_at.localeCompare(b.created_at) : payload.sort === 'most_used' ? b.use_count - a.use_count : b.created_at.localeCompare(a.created_at)); return { items: items.slice(Number(payload.offset) || 0, (Number(payload.offset) || 0) + (Number(payload.limit) || 100)), total: items.length }; }
    case 'get_clip': return clips.find(c => c.id === payload.id);
    case 'toggle_pin': clips = clips.map(c => c.id === payload.id ? { ...c, pinned: !c.pinned } : c); return null;
    case 'save_clip': clips = clips.map(c => c.id === payload.id ? { ...c, ...payload } as Clip : c); return null;
    case 'create_clip': { const item = clip(crypto.randomUUID(), String(payload.title), String(payload.content_text), 'text', 0, { is_snippet: !!payload.is_snippet, collection_id: payload.collection_id as string | null }); clips = [item, ...clips]; return item; }
    case 'delete_clips': { const ids = payload.ids as string[]; deleted.push(...clips.filter(c => ids.includes(c.id))); clips = clips.filter(c => !ids.includes(c.id)); return null; }
    case 'undo_delete': { const ids = payload.ids as string[]; clips.push(...deleted.filter(c => ids.includes(c.id))); deleted = deleted.filter(c => !ids.includes(c.id)); return null; }
    case 'move_clips': clips = clips.map(c => (payload.ids as string[]).includes(c.id) ? { ...c, collection_id: payload.collection_id as string | null } : c); return null;
    case 'create_collection': collections = [...collections, { id: crypto.randomUUID(), name: String(payload.name), icon: null, color: null, sort: collections.length }]; return null;
    case 'rename_collection': collections = collections.map(c => c.id === payload.id ? { ...c, name: String(payload.name) } : c); return null;
    case 'delete_collection': collections = collections.filter(c => c.id !== payload.id); clips = clips.map(c => c.collection_id === payload.id ? { ...c, collection_id: null } : c); return null;
    case 'merge_clips': { const text = (payload.ids as string[]).map(id => clips.find(c => c.id === id)?.content_text || '').join(String(payload.separator)); const item = clip(crypto.randomUUID(), 'Merged clips', text, 'text', 0); clips = [item, ...clips]; return item; }
    case 'save_settings': settings = { ...settings, ...(payload.settings as typeof settings) }; return null;
    case 'pause_capture': settings = { ...settings, paused: !!payload.paused }; return null;
    case 'clear_history': clips = clips.filter(c => c.pinned || c.is_snippet); return null;
    case 'storage_info': return { total_clips: clips.length, total_images: 1, db_size_bytes: 82000, images_size_bytes: 2860000, total_size_bytes: 2942000, storage_path: 'Development design fixture', breakdown: Object.fromEntries(['text', 'image', 'link', 'code', 'files'].map(kind => [kind, { count: clips.filter(c => c.kind === kind).length, bytes: clips.filter(c => c.kind === kind).reduce((sum, c) => sum + c.size_bytes, 0) }])), trash_count: deleted.length };
    default: throw new Error('Design preview only. Open the desktop app to use this native action.');
  }
}
