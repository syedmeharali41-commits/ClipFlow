import { describe, expect, it } from 'vitest';
import { decodeResult, encodePayload } from './transport';
describe('SQLite IDs at the native boundary', () => {
  it('converts selected and drag/drop IDs to native integers while preserving nullable collection filters', () => {
    expect(
      encodePayload({
        id: '42',
        ids: ['7', '42'],
        collection_id: '3',
        query: '12',
        settings: { max_items: 100 },
      }),
    ).toEqual({
      id: 42,
      ids: [7, 42],
      collection_id: 3,
      query: '12',
      settings: { max_items: 100 },
    });
    expect(encodePayload({ collection_id: null })).toEqual({ collection_id: null });
    expect(encodePayload({ id: '42', expected_queue_head: '42' })).toEqual({
      id: 42,
      expected_queue_head: 42,
    });
  });
  it('rejects malformed IDs instead of sending a lossy or null collection move', () => {
    expect(() => encodePayload({ id: '3x' })).toThrow('identifier');
    expect(() => encodePayload({ ids: ['9007199254740993'] })).toThrow('identifier');
    expect(() => encodePayload({ expected_queue_head: '3x' })).toThrow('identifier');
    expect(() => encodePayload({ expected_queue_head: null })).toThrow('identifier');
  });
  it('normalizes IDs throughout native state and paged clip responses for stable DOM selection', () => {
    expect(
      decodeResult({
        collections: [{ id: 3, name: 'Work' }],
        items: [{ id: 42, collection_id: 3, files: ['C:\\12.txt'] }],
        total: 1,
      }),
    ).toEqual({
      collections: [{ id: '3', name: 'Work' }],
      items: [{ id: '42', collection_id: '3', files: ['C:\\12.txt'] }],
      total: 1,
    });
  });
});
