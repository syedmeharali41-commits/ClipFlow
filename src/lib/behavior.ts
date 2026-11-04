export function stableSelection(ids: string[], selected: string | null): string | null {
  return selected && ids.includes(selected) ? selected : (ids[0] ?? null);
}
export function placeholders(text: string): string[] {
  return [
    ...new Set([...text.matchAll(/\{\{\s*([\w .-]+?)\s*\}\}/g)].map((match) => match[1].trim())),
  ];
}
export function expandTemplate(text: string, values: Record<string, string>): string {
  return text.replace(/\{\{\s*([\w .-]+?)\s*\}\}/g, (_, raw: string) => {
    const key = raw.trim();
    if (!Object.prototype.hasOwnProperty.call(values, key) || !values[key].trim())
      throw new Error(`Enter a value for ${key}`);
    return values[key];
  });
}
export function quickIndex(key: string, alt: boolean, ctrl: boolean, meta: boolean): number | null {
  return alt && !ctrl && !meta && /^[1-9]$/.test(key) ? Number(key) - 1 : null;
}
export function searchPayload(filters: Record<string, unknown>, offset = 0) {
  return { ...filters, offset, limit: 100 };
}
export function isEditor(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    !!target.closest('input,textarea,select,[contenteditable="true"],[role="textbox"]')
  );
}
export function queueIds(value: unknown): string[] {
  const ids = Array.isArray(value)
    ? value
    : value && typeof value === 'object'
      ? (value as { ids?: unknown }).ids
      : null;
  if (!Array.isArray(ids) || ids.some((id) => typeof id !== 'string' && typeof id !== 'number'))
    throw new Error('Invalid native paste queue.');
  return ids.map(String);
}
export function formatBytes(value: number): string {
  if (!value) return '0 B';
  const unit = Math.min(3, Math.floor(Math.log(value) / Math.log(1024)));
  return `${(value / 1024 ** unit).toFixed(unit ? 1 : 0)} ${['B', 'KB', 'MB', 'GB'][unit]}`;
}
