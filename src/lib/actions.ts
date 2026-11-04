import { placeholders, queueIds } from './behavior';
import { command } from './native';
import { useStore } from './store';
import type { Clip, PasteMode } from './types';

export async function performPaste(clip: Clip | undefined, mode: PasteMode) {
  const state = useStore.getState();
  try {
    await state.waitForQueue();
    let item = clip;
    let expectedQueueHead: string | undefined;
    if (useStore.getState().settings.sequential_paste) {
      const ids = queueIds(await command('get_queue'));
      state.syncQueue(ids);
      const head = ids[0];
      if (head !== undefined) {
        expectedQueueHead = head;
        try {
          item = await command<Clip>('get_clip', { id: String(head) });
          if (!item || item.id !== String(head)) throw new Error('Clip not found');
        } catch {
          throw new Error(
            'The first queued clip is unavailable. Clear the queue or choose a new queue before pasting.',
          );
        }
      }
    }
    if (!item) throw new Error('Select a clip to paste.');
    return await performClip({ ...item }, mode, undefined, expectedQueueHead);
  } catch (error) {
    state.notify(String(error), true);
    throw error;
  }
}

export async function performClip(
  clip: Clip,
  action: 'copy' | PasteMode,
  text?: string,
  expectedQueueHead?: string,
) {
  const state = useStore.getState();
  if (text === undefined && clip.is_snippet && placeholders(clip.content_text || '').length) {
    state.setDialog({
      type: 'template',
      clip: { ...clip },
      action,
      ...(expectedQueueHead !== undefined ? { expectedQueueHead } : {}),
    });
    return;
  }
  try {
    if (action !== 'copy' && expectedQueueHead !== undefined) await state.waitForQueue();
    const result = await command<{ message?: string }>(
      action === 'copy' ? 'copy_clip' : 'paste_clip',
      {
        id: clip.id,
        ...(action !== 'copy'
          ? {
              mode: action,
              ...(expectedQueueHead !== undefined
                ? { expected_queue_head: expectedQueueHead }
                : {}),
            }
          : {}),
        ...(text !== undefined ? { text } : {}),
      },
    );
    if (action === 'copy') state.notify(result?.message || 'Copied to clipboard');
  } catch (error) {
    state.notify(String(error), true);
    throw error;
  }
}
export async function nativeAction(op: string, payload?: Record<string, unknown>) {
  try {
    const result = await command<{ message?: string } | null>(op, payload);
    if (result?.message) useStore.getState().notify(result.message);
    if (['import_data', 'cleanup'].includes(op)) await useStore.getState().refresh();
    return result;
  } catch (error) {
    useStore.getState().notify(String(error), true);
    throw error;
  }
}
