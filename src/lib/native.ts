import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Target } from './types';
import { decodeResult, encodePayload } from './transport';

export const native = isTauri();
export const demo = import.meta.env.DEV && new URLSearchParams(location.search).get('demo') === '1';
export const quick = new URLSearchParams(location.search).get('window') === 'quickpaste' || (native && getCurrentWindow().label === 'quickpaste');
export async function command<T = unknown>(op: string, payload: Record<string, unknown> = {}): Promise<T> {
  if (demo && !native) return (await import('./demo')).demoCommand(op, payload) as Promise<T>;
  if (!native) throw new Error('This action needs the ClipFlow desktop app. Clipboard capture and system access are unavailable in browser preview.');
  return decodeResult(await invoke('execute_command', { op, payload: encodePayload(payload) })) as T;
}
export async function subscribe(name: string, callback: (payload: unknown) => void): Promise<() => void> {
  if (!native) return () => {};
  return listen(name, event => callback(event.payload));
}
export async function windowAction(action: 'minimize' | 'toggleMaximize' | 'close') {
  if (!native) throw new Error('Window controls are available in the desktop app.');
  return getCurrentWindow()[action]();
}
export function asset(path: string | null): string | undefined {
  if (!path) return undefined;
  if (/^https?:/i.test(path)) return undefined;
  if (/^(data:|asset:|blob:)/i.test(path)) return path;
  return native ? convertFileSrc(path) : undefined;
}
export function targetLabel(value: unknown): string {
  if (typeof value === 'string') return value || 'previous app';
  if (value && typeof value === 'object') {
    const target = value as Target & { target_app?: unknown };
    if (target.name) return target.name;
    if (target.target_app) return targetLabel(target.target_app);
  }
  return 'previous app';
}
