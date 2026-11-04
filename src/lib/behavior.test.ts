import { describe, expect, it } from 'vitest';
import {
  expandTemplate,
  placeholders,
  quickIndex,
  searchPayload,
  stableSelection,
} from './behavior';
describe('stable clip identity', () => {
  it('keeps selected identity when a newly captured clip enters the first row', () => {
    expect(stableSelection(['new', 'a', 'b'], 'b')).toBe('b');
  });
  it('selects a valid item after deletion and handles an empty search', () => {
    expect(stableSelection(['a', 'b'], 'removed')).toBe('a');
    expect(stableSelection([], 'b')).toBeNull();
  });
});
describe('snippet expansion', () => {
  it('deduplicates named fields without interpreting replacement dollars', () => {
    expect(placeholders('Hi {{ name }}, {{name}} owes {{amount}}')).toEqual(['name', 'amount']);
    expect(expandTemplate('Hi {{ name }}, total {{amount}}', { name: '$&', amount: '$25' })).toBe(
      'Hi $&, total $25',
    );
  });
  it('refuses unresolved fields instead of pasting unfinished templates', () => {
    expect(() => expandTemplate('Hi {{name}}', {})).toThrow('name');
  });
});
describe('quick paste keys', () => {
  it('requires Alt and excludes conflicting modifiers and zero', () => {
    expect(quickIndex('1', true, false, false)).toBe(0);
    expect(quickIndex('9', true, false, false)).toBe(8);
    expect(quickIndex('1', false, false, false)).toBeNull();
    expect(quickIndex('1', true, true, false)).toBeNull();
    expect(quickIndex('0', true, false, false)).toBeNull();
  });
});
describe('native query contract', () => {
  it('sends every active filter and paging bounds to native full-text search', () => {
    expect(
      searchPayload(
        {
          query: 'invoice',
          kind: 'text',
          view: 'pinned',
          collection_id: 'c1',
          source_app: 'Code',
          from: '2026-11-01',
          to: '2026-11-02',
          sort: 'oldest',
        },
        100,
      ),
    ).toEqual({
      query: 'invoice',
      kind: 'text',
      view: 'pinned',
      collection_id: 'c1',
      source_app: 'Code',
      from: '2026-11-01',
      to: '2026-11-02',
      sort: 'oldest',
      offset: 100,
      limit: 100,
    });
  });
});
