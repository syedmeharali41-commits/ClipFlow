function identifier(value: unknown): number {
  if ((typeof value !== 'string' || !/^\d+$/.test(value)) && typeof value !== 'number')
    throw new Error('Invalid clip or collection identifier.');
  const number = Number(value);
  if (!Number.isSafeInteger(number) || number < 1)
    throw new Error('Invalid clip or collection identifier.');
  return number;
}
export function encodePayload(payload: Record<string, unknown>): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(payload).map(([key, value]) => [
      key,
      key === 'ids'
        ? Array.isArray(value)
          ? value.map(identifier)
          : (() => {
              throw new Error('Invalid identifiers.');
            })()
        : key === 'expected_queue_head'
          ? identifier(value)
          : (key === 'id' || key === 'collection_id') && value != null
            ? identifier(value)
            : value,
    ]),
  );
}
export function decodeResult(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(decodeResult);
  if (value && typeof value === 'object')
    return Object.fromEntries(
      Object.entries(value).map(([key, child]) => [
        key,
        (key === 'id' || key === 'collection_id') && typeof child === 'number'
          ? String(child)
          : decodeResult(child),
      ]),
    );
  return value;
}
