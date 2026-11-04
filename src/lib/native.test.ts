import { beforeEach, expect, it, vi } from 'vitest';

const bridge = vi.hoisted(() => ({ native: false, invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({
  isTauri: () => bridge.native,
  invoke: bridge.invoke,
  convertFileSrc: (path: string) => path,
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ label: 'main' }) }));

beforeEach(() => {
  vi.resetModules();
  bridge.invoke.mockReset();
  bridge.native = false;
  window.history.replaceState(null, '', '/?demo=1');
});

it('rejects browser commands even with the former demo query', async () => {
  const { command } = await import('./native');
  await expect(command('get_state')).rejects.toThrow('desktop app');
  expect(bridge.invoke).not.toHaveBeenCalled();
});

it('uses real native IPC, numeric IDs and decoded results with the former demo query', async () => {
  bridge.native = true;
  bridge.invoke.mockResolvedValue({ id: 42, collection_id: 7 });
  const { command } = await import('./native');
  await expect(command('get_clip', { id: '42' })).resolves.toEqual({
    id: '42',
    collection_id: '7',
  });
  expect(bridge.invoke).toHaveBeenCalledWith('execute_command', {
    op: 'get_clip',
    payload: { id: 42 },
  });
});

it('propagates a native failure without falling back to simulated success', async () => {
  bridge.native = true;
  bridge.invoke.mockRejectedValue(new Error('Database unavailable'));
  const { command } = await import('./native');
  await expect(command('create_collection', { name: 'Work' })).rejects.toThrow(
    'Database unavailable',
  );
});
