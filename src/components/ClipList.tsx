import { useEffect, useMemo, useRef, useState } from 'react';
import { measureElement, useVirtualizer } from '@tanstack/react-virtual';
import { formatDistanceToNowStrict, isToday, isYesterday } from 'date-fns';
import {
  Search,
  SlidersHorizontal,
  X,
  Pin,
  Plus,
  Trash2,
  Combine,
  ListOrdered,
  CheckSquare,
  FileText,
  FileImage,
  Link2,
  Code2,
  ChevronDown,
  Pause,
  Play,
  ZoomIn,
} from 'lucide-react';
import { useStore, report } from '../lib/store';
import { ClipIcon, Empty, IconButton, Shortcut } from './UI';
import type { Clip, Kind } from '../lib/types';
import { asset } from '../lib/native';
import { performClip } from '../lib/actions';
import { quickClipText } from '../lib/clip-display';

export function relativeTime(value: string) {
  try {
    return formatDistanceToNowStrict(new Date(value), { addSuffix: true });
  } catch {
    return '';
  }
}
function shortTime(value: string) {
  try {
    return formatDistanceToNowStrict(new Date(value)).replace(
      /\s*(second|minute|hour|day|month|year)s?/,
      (_, unit: string) =>
        ({ second: 's', minute: 'm', hour: 'h', day: 'd', month: 'mo', year: 'y' })[unit] || unit,
    );
  } catch {
    return '';
  }
}
export function groupLabel(value: string) {
  const date = new Date(value);
  return isToday(date) ? 'Today' : isYesterday(date) ? 'Yesterday' : 'Earlier';
}
export function Highlight({ text, query }: { text: string; query: string }) {
  if (!query.trim()) return <>{text}</>;
  const needle = query.trim().toLowerCase(),
    index = text.toLowerCase().indexOf(needle);
  return index < 0 ? (
    <>{text}</>
  ) : (
    <>
      {text.slice(0, index)}
      <mark>{text.slice(index, index + needle.length)}</mark>
      {text.slice(index + needle.length)}
    </>
  );
}
function QuickPinButton({ clip }: { clip: Clip }) {
  const [busy, setBusy] = useState(false);
  return (
    <IconButton
      className="icon-button quick-pin-button"
      label={clip.pinned ? 'Unpin clip' : 'Pin clip'}
      aria-pressed={clip.pinned}
      disabled={busy}
      onClick={(event) => {
        event.stopPropagation();
        if (busy) return;
        setBusy(true);
        report(
          useStore
            .getState()
            .mutate('toggle_pin', { id: clip.id })
            .finally(() => setBusy(false)),
        );
      }}
    >
      <Pin size={14} fill={clip.pinned ? 'currentColor' : 'none'} />
    </IconButton>
  );
}
export function SearchBox({ quick = false }: { quick?: boolean }) {
  const query = useStore((s) => s.filters.query);
  const [value, setValue] = useState(query);
  useEffect(() => setValue(query), [query]);
  useEffect(() => {
    const timer = setTimeout(() => {
      if (value !== useStore.getState().filters.query)
        useStore.getState().setFilters({ query: value });
    }, 45);
    return () => clearTimeout(timer);
  }, [value]);
  return (
    <div className="search-box">
      <Search size={19} />
      <input
        id="clip-search"
        type="search"
        autoComplete="off"
        spellCheck={false}
        value={value}
        onChange={(event) => setValue(event.target.value)}
        placeholder={quick ? 'Search clips…' : 'Search your clipboard'}
        aria-label="Search clipboard"
      />
      {value ? (
        <IconButton
          label="Clear search"
          onClick={() => {
            setValue('');
            useStore.getState().setFilters({ query: '' });
            document.getElementById('clip-search')?.focus();
          }}
        >
          <X size={15} />
        </IconButton>
      ) : quick ? (
        <Shortcut>Ctrl + K</Shortcut>
      ) : null}
    </div>
  );
}
export function FilterChips({ quick = false }: { quick?: boolean }) {
  const state = useStore();
  const chips: { kind: Kind | 'pinned'; label: string; Icon?: typeof FileText }[] = quick
    ? [
        { kind: 'all', label: 'All' },
        { kind: 'text', label: 'Text', Icon: FileText },
        { kind: 'image', label: 'Images', Icon: FileImage },
        { kind: 'pinned', label: 'Pinned', Icon: Pin },
      ]
    : [
        { kind: 'all', label: 'All' },
        { kind: 'text', label: 'Text', Icon: FileText },
        { kind: 'image', label: 'Images', Icon: FileImage },
        { kind: 'link', label: 'Links', Icon: Link2 },
        { kind: 'code', label: 'Code', Icon: Code2 },
      ];
  return (
    <div className="filter-chips" aria-label="Clip type filters">
      {chips.map(({ kind, label, Icon }) => (
        <button
          key={kind}
          className={`chip ${(kind === 'pinned' ? state.filters.view === 'pinned' : state.filters.kind === kind && (!quick || state.filters.view !== 'pinned')) ? 'selected' : ''}`}
          aria-pressed={
            kind === 'pinned'
              ? state.filters.view === 'pinned'
              : state.filters.kind === kind && (!quick || state.filters.view !== 'pinned')
          }
          onClick={() =>
            state.setFilters(
              kind === 'pinned'
                ? { view: 'pinned', kind: 'all' }
                : { kind, ...(quick ? { view: 'all' as const } : {}) },
            )
          }
        >
          {Icon && <Icon size={15} />}
          <span>{label}</span>
        </button>
      ))}
    </div>
  );
}
function AdvancedFilters() {
  const { filters, setFilters, collections } = useStore();
  return (
    <div className="advanced-filters">
      <label>
        From
        <input
          type="date"
          value={filters.from}
          onChange={(e) => setFilters({ from: e.target.value })}
        />
      </label>
      <label>
        Through
        <input
          type="date"
          value={filters.to}
          onChange={(e) => setFilters({ to: e.target.value })}
        />
      </label>
      <label>
        Source app
        <input
          value={filters.source_app}
          placeholder="Any app"
          onChange={(e) => setFilters({ source_app: e.target.value })}
        />
      </label>
      <label>
        Collection
        <select
          value={filters.collection_id || ''}
          onChange={(e) => setFilters({ collection_id: e.target.value || null })}
        >
          <option value="">All collections</option>
          {collections.map((c) => (
            <option value={c.id} key={c.id}>
              {c.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        Content
        <select value={filters.kind} onChange={(e) => setFilters({ kind: e.target.value as Kind })}>
          <option value="all">All types</option>
          <option value="text">Text</option>
          <option value="image">Images</option>
          <option value="link">Links</option>
          <option value="code">Code</option>
          <option value="files">Files</option>
        </select>
      </label>
      <button
        className="text-button"
        onClick={() =>
          setFilters({ from: '', to: '', source_app: '', kind: 'all', collection_id: null })
        }
      >
        Reset filters
      </button>
    </div>
  );
}
function ListOptions() {
  const state = useStore();
  return (
    <details className="list-options">
      <summary aria-label="List options">
        <SlidersHorizontal size={18} />
      </summary>
      <div className="popover">
        <label>
          Sort by
          <select
            value={state.filters.sort}
            onChange={(event) =>
              state.setFilters({ sort: event.target.value as 'newest' | 'oldest' | 'most_used' })
            }
          >
            <option value="newest">Newest first</option>
            <option value="oldest">Oldest first</option>
            <option value="most_used">Most used</option>
          </select>
        </label>
        <label>
          Row density
          <select
            value={state.settings.density}
            onChange={(event) =>
              report(
                state.saveSettings({ density: event.target.value as 'comfortable' | 'compact' }),
              )
            }
          >
            <option value="comfortable">Comfortable</option>
            <option value="compact">Compact</option>
          </select>
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={state.group}
            onChange={(event) => state.setGroup(event.target.checked)}
          />
          Group by date
        </label>
        <button onClick={() => state.setChecked(state.clips.map((c) => c.id))}>
          <CheckSquare size={15} />
          Select loaded clips
        </button>
        <button onClick={() => state.setDialog({ type: 'snippet' })}>
          <Plus size={15} />
          New snippet
        </button>
        <button
          onClick={() =>
            report(state.saveSettings({ sequential_paste: !state.settings.sequential_paste }))
          }
        >
          <ListOrdered size={15} />
          {state.settings.sequential_paste ? 'Disable' : 'Enable'} sequential paste
        </button>
      </div>
    </details>
  );
}
export function VirtualClipList({ quick = false }: { quick?: boolean }) {
  const state = useStore();
  const parent = useRef<HTMLDivElement>(null);
  const previousSelection = useRef<string | null>(null);
  const rows = useMemo(() => {
    const rows: (
      { type: 'header'; label: string } | { type: 'clip'; clip: Clip; index: number }
    )[] = [];
    let last = '';
    state.clips.forEach((clip, index) => {
      const label = groupLabel(clip.created_at);
      if (state.group && !quick && last !== label) {
        rows.push({ type: 'header', label });
        last = label;
      }
      rows.push({ type: 'clip', clip, index });
    });
    return rows;
  }, [state.clips, state.group, quick]);
  const compact = state.settings.density === 'compact';
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parent.current,
    estimateSize: (index) =>
      rows[index]?.type === 'header'
        ? 35
        : quick
          ? rows[index].clip.kind === 'image'
            ? 196
            : compact
              ? 54
              : 62
          : compact
            ? 66
            : 86,
    overscan: 8,
    getItemKey: (index) => (rows[index].type === 'clip' ? rows[index].clip.id : `header-${index}`),
    measureElement: (element, entry, instance) => {
      const height = measureElement(element, entry, instance);
      // Hidden windows have no layout yet; retain the estimate until shown.
      return height > 0
        ? height
        : instance.options.estimateSize(Number(element.getAttribute('data-index')));
    },
  });
  const virtualRows = virtual.getVirtualItems();
  const lastIndex = virtualRows[virtualRows.length - 1]?.index ?? 0;
  useEffect(() => {
    virtual.measure();
  }, [compact, quick, virtual]);
  useEffect(() => {
    if (lastIndex >= rows.length - 8 && state.clips.length < state.total) void state.loadMore();
  }, [lastIndex, rows.length, state.clips.length, state.total, state.loadMore]);
  useEffect(() => {
    if (previousSelection.current === state.selectedId) return;
    previousSelection.current = state.selectedId;
    const index = rows.findIndex((row) => row.type === 'clip' && row.clip.id === state.selectedId);
    if (
      index >= 0 &&
      (parent.current?.contains(document.activeElement) ||
        document.activeElement?.id === 'clip-search')
    )
      virtual.scrollToIndex(index, { align: 'auto' });
  }, [state.selectedId, rows, virtual]);
  const filtered = !!(
    state.filters.query ||
    state.filters.kind !== 'all' ||
    state.filters.source_app ||
    state.filters.from ||
    state.filters.to ||
    state.filters.collection_id ||
    state.filters.view !== 'all'
  );
  const selectedVisible = virtualRows.some((item) => {
    const row = rows[item.index];
    return row.type === 'clip' && row.clip.id === state.selectedId;
  });
  return (
    <div
      ref={parent}
      className={`clip-list ${compact ? 'compact' : ''}`}
      role="listbox"
      aria-label="Clipboard history"
      aria-multiselectable={!quick}
      aria-activedescendant={selectedVisible ? `clip-${state.selectedId}` : undefined}
      tabIndex={0}
      data-clip-list="true"
      aria-busy={state.loading}
    >
      {!state.clips.length ? (
        state.loading ? (
          <div className="skeleton-list" aria-label="Loading clips">
            {[1, 2, 3, 4].map((n) => (
              <div key={n} className="skeleton" />
            ))}
          </div>
        ) : (
          <Empty filtered={filtered} />
        )
      ) : (
        <div className="virtual-space" style={{ height: virtual.getTotalSize() }}>
          {virtualRows.map((item) => {
            const row = rows[item.index];
            if (row.type === 'header')
              return (
                <div
                  key={item.key}
                  className="date-heading"
                  style={{ transform: `translateY(${item.start}px)`, height: item.size }}
                >
                  {row.label}
                </div>
              );
            const clip = row.clip,
              selected = state.selectedId === clip.id;
            return (
              <div
                key={item.key}
                ref={quick ? virtual.measureElement : undefined}
                data-index={item.index}
                style={{
                  transform: `translateY(${item.start}px)`,
                  height: quick && clip.kind !== 'image' ? undefined : item.size,
                }}
                className="virtual-row"
              >
                <div
                  id={`clip-${clip.id}`}
                  role="option"
                  aria-selected={selected || state.checked.includes(clip.id)}
                  className={`clip-row ${selected ? 'selected' : ''} ${quick && clip.kind === 'image' ? 'quick-image-row' : ''}`}
                  onClick={(event) => {
                    state.select(clip.id);
                    if (quick) {
                      report(performClip({ ...clip }, 'original'));
                      return;
                    }
                    if (event.ctrlKey || event.metaKey || event.shiftKey) state.check(clip.id);
                    parent.current?.focus();
                  }}
                  draggable
                  onDragStart={(event) => {
                    const ids = state.checked.includes(clip.id) ? state.checked : [clip.id];
                    event.dataTransfer.setData('application/x-clipflow', JSON.stringify(ids));
                    event.dataTransfer.effectAllowed = 'move';
                  }}
                >
                  {quick && clip.kind === 'image' ? (
                    <div className="quick-image-preview">
                      <ClipIcon clip={clip} preview />
                      <IconButton
                        label="Preview image"
                        onClick={(event) => {
                          event.stopPropagation();
                          state.setDialog({ type: 'zoom', clip: { ...clip } });
                        }}
                      >
                        <ZoomIn size={17} />
                      </IconButton>
                    </div>
                  ) : !quick ? (
                    <ClipIcon clip={clip} />
                  ) : null}
                  <div className="clip-row-content">
                    <strong
                      title={
                        quick
                          ? `${(clip.content_text || clip.title).slice(0, 500)}\n${clip.source_app || 'Unknown app'} · ${relativeTime(clip.created_at)}`
                          : undefined
                      }
                    >
                      <Highlight
                        text={quick ? quickClipText(clip) : clip.title || 'Untitled clip'}
                        query={state.filters.query}
                      />
                    </strong>
                    {!quick && (
                      <>
                        <span className="clip-excerpt">
                          <Highlight
                            text={
                              clip.kind === 'image'
                                ? `${clip.width || '—'} × ${clip.height || '—'} · Image`
                                : clip.kind === 'files'
                                  ? `${clip.files?.length || 0} files · ${clip.files?.join(', ') || ''}`
                                  : (clip.content_text || 'Rich text clip').replace(/\s+/g, ' ')
                            }
                            query={state.filters.query}
                          />
                        </span>
                        <span className="clip-meta">
                          {clip.source_icon && <img src={asset(clip.source_icon)} alt="" />}
                          <Highlight
                            text={clip.source_app || 'Unknown app'}
                            query={state.filters.query}
                          />
                          <span aria-hidden="true">·</span>
                          {relativeTime(clip.created_at)}
                        </span>
                      </>
                    )}
                  </div>
                  {quick ? (
                    <div className="quick-row-aside">
                      <QuickPinButton clip={clip} />
                      <div className="quick-age">
                        <time dateTime={clip.created_at} title={relativeTime(clip.created_at)}>
                          {shortTime(clip.created_at)}
                        </time>
                        {clip.kind !== 'image' && row.index < 9 && (
                          <Shortcut>Alt {row.index + 1}</Shortcut>
                        )}
                      </div>
                    </div>
                  ) : (
                    <div className="row-end">
                      {clip.pinned && <Pin size={14} />}
                      <input
                        className={`row-check ${state.checked.length ? 'show' : ''}`}
                        aria-label={`Select ${clip.title}`}
                        type="checkbox"
                        checked={state.checked.includes(clip.id)}
                        onClick={(e) => e.stopPropagation()}
                        onChange={() => state.check(clip.id)}
                      />
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
      {state.loadingMore && (
        <div className="loading-more" role="status">
          Loading more clips…
        </div>
      )}
    </div>
  );
}
export default function ClipList() {
  const state = useStore();
  const [advanced, setAdvanced] = useState(false);
  const collection = state.collections.find((c) => c.id === state.filters.collection_id);
  const title =
    collection?.name ||
    { all: 'All clips', pinned: 'Pinned', snippets: 'Snippets' }[state.filters.view];
  const activeFilters = !!(
    state.filters.source_app ||
    state.filters.from ||
    state.filters.to ||
    state.filters.kind === 'files'
  );
  return (
    <section className="list-column" aria-label={title}>
      <div className="list-top">
        <div className="list-heading">
          <h1>{title}</h1>
          <div className="list-heading-actions">
            {state.filters.view === 'snippets' && (
              <IconButton
                label="Create snippet"
                onClick={() => state.setDialog({ type: 'snippet' })}
              >
                <Plus size={18} />
              </IconButton>
            )}
            <ListOptions />
          </div>
        </div>
        <SearchBox />
        <div className="filter-line">
          <FilterChips />
          <IconButton
            label="More filters"
            aria-expanded={advanced}
            onClick={() => setAdvanced(!advanced)}
          >
            <ChevronDown size={16} className={activeFilters ? 'accent-text' : ''} />
          </IconButton>
        </div>
        {advanced && <AdvancedFilters />}
      </div>
      {state.checked.length > 0 && (
        <div className="bulk-toolbar">
          <span>{state.checked.length} selected</span>
          <IconButton
            label="Merge selected clips"
            disabled={state.checked.length < 2}
            onClick={() => state.setDialog({ type: 'merge', ids: [...state.checked] })}
          >
            <Combine size={17} />
          </IconButton>
          <IconButton
            label="Queue selected clips"
            onClick={() =>
              report(
                state.saveSettings({ sequential_paste: true }).then(async () => {
                  await state.setQueue([...state.checked]);
                  state.notify('Paste queue ready. Clips paste in selection order.');
                }),
              )
            }
          >
            <ListOrdered size={17} />
          </IconButton>
          <IconButton
            label="Delete selected clips"
            onClick={() => report(state.remove([...state.checked]))}
          >
            <Trash2 size={16} />
          </IconButton>
          <IconButton label="Clear selection" onClick={() => state.setChecked([])}>
            <X size={16} />
          </IconButton>
        </div>
      )}
      {state.settings.sequential_paste && (
        <div className="queue-toolbar">
          <ListOrdered size={16} />
          <span>
            {state.queue.length
              ? `${state.queue.length} clips in paste queue`
              : 'Sequential paste enabled'}
          </span>
          {state.queue.length > 0 && (
            <button className="text-button" onClick={() => report(state.setQueue([]))}>
              Clear
            </button>
          )}
        </div>
      )}
      <VirtualClipList />
      <div className="list-status">
        <span>
          {state.total.toLocaleString()} {state.total === 1 ? 'clip' : 'clips'}
        </span>
        <button className="capture-status" onClick={() => report(state.setPaused(!state.paused))}>
          {state.paused ? <Pause size={11} /> : <Play size={11} />}Capture{' '}
          {state.paused ? 'paused' : 'on'}
        </button>
      </div>
    </section>
  );
}
