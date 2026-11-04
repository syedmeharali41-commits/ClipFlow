import type { Clip } from './types';

export function quickClipText(clip: Pick<Clip, 'title' | 'content_text' | 'files' | 'kind'>) {
  if (clip.kind === 'files' && clip.files.length) return clip.files.join('\n');
  return clip.content_text || clip.title || 'Untitled clip';
}
