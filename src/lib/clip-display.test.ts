import { expect, it } from 'vitest';
import { quickClipText } from './clip-display';

it('shows the complete copied text and file paths instead of a shortened title', () => {
  const text = 'First line\n\nComplete second line, including the ending.';
  expect(quickClipText({ kind: 'text', title: 'First line…', content_text: text, files: [] })).toBe(
    text,
  );
  expect(
    quickClipText({
      kind: 'files',
      title: '2 files',
      content_text: null,
      files: ['C:\\Design\\brief.pdf', 'C:\\Design\\logo.png'],
    }),
  ).toBe('C:\\Design\\brief.pdf\nC:\\Design\\logo.png');
});

it('uses the saved title when a clip has no plain text', () => {
  expect(
    quickClipText({ kind: 'image', title: 'Saved image', content_text: null, files: [] }),
  ).toBe('Saved image');
});
