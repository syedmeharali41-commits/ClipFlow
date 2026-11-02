import { format, isValid } from 'date-fns';

/**
 * Safely format a timestamp string.
 * Returns fallback if timestamp is null, undefined, empty, or unparseable.
 */
export function safeFormat(
  timestamp: string | null | undefined,
  fmt: string,
  fallback = '—'
): string {
  if (!timestamp) return fallback;
  try {
    const d = new Date(timestamp);
    return isValid(d) ? format(d, fmt) : fallback;
  } catch {
    return fallback;
  }
}

/**
 * Returns a lowercase formatted date string for search matching.
 * Returns empty string for invalid/missing timestamps (not matched).
 */
export function searchableDate(timestamp: string | null | undefined): string {
  return safeFormat(timestamp, 'PPpp', '').toLowerCase();
}
