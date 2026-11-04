import {
  Clipboard,
  Pin,
  Code2,
  Folder,
  Plus,
  Database,
  Settings,
  MoreHorizontal,
  Pencil,
  Trash2,
} from 'lucide-react';
import { report, useStore } from '../lib/store';
import type { Collection, View } from '../lib/types';

function CollectionRow({ collection }: { collection: Collection }) {
  const state = useStore();
  const active = state.filters.collection_id === collection.id && state.page === 'library';
  return (
    <div
      className={`collection-row ${active ? 'active' : ''}`}
      onDragOver={(event) => {
        event.preventDefault();
        event.dataTransfer.dropEffect = 'move';
        event.currentTarget.classList.add('drop-target');
      }}
      onDragLeave={(event) => event.currentTarget.classList.remove('drop-target')}
      onDrop={(event) => {
        event.preventDefault();
        event.currentTarget.classList.remove('drop-target');
        try {
          const ids = JSON.parse(event.dataTransfer.getData('application/x-clipflow')) as unknown;
          if (Array.isArray(ids) && ids.every((id) => typeof id === 'string'))
            report(
              state
                .mutate('move_clips', { ids, collection_id: collection.id })
                .then(() => state.notify(`Moved to ${collection.name}`)),
            );
        } catch {
          state.notify('This item cannot be moved to a collection.', true);
        }
      }}
    >
      <button
        className="nav-item"
        aria-current={active ? 'page' : undefined}
        onClick={() => {
          state.setPage('library');
          state.setFilters({ collection_id: collection.id, view: 'all' });
        }}
      >
        <Folder size={18} style={collection.color ? { color: collection.color } : undefined} />
        <span>{collection.name}</span>
      </button>
      <details className="collection-menu">
        <summary aria-label={`Options for ${collection.name}`}>
          <MoreHorizontal size={15} />
        </summary>
        <div className="popover">
          <button onClick={() => state.setDialog({ type: 'collection', collection })}>
            <Pencil size={15} />
            Rename
          </button>
          <button
            className="danger-text"
            onClick={() => state.setDialog({ type: 'delete-collection', collection })}
          >
            <Trash2 size={15} />
            Delete collection
          </button>
        </div>
      </details>
    </div>
  );
}
export default function Sidebar() {
  const state = useStore();
  const items: { view: View; label: string; Icon: typeof Clipboard; count: number }[] = [
    { view: 'all', label: 'All clips', Icon: Clipboard, count: state.counts.all },
    { view: 'pinned', label: 'Pinned', Icon: Pin, count: state.counts.pinned },
    { view: 'snippets', label: 'Snippets', Icon: Code2, count: state.counts.snippets },
  ];
  return (
    <aside className="sidebar" aria-label="Library navigation">
      <div className="sidebar-scroll">
        <h2 className="section-label">Library</h2>
        <nav>
          {items.map(({ view, label, Icon, count }) => {
            const active =
              state.page === 'library' &&
              state.filters.view === view &&
              !state.filters.collection_id;
            return (
              <button
                key={view}
                className={`nav-item ${active ? 'active' : ''}`}
                aria-current={active ? 'page' : undefined}
                onClick={() => {
                  state.setPage('library');
                  state.setFilters({ view, collection_id: null });
                }}
              >
                <Icon size={18} />
                <span>{label}</span>
                <span className="nav-count">{count.toLocaleString()}</span>
              </button>
            );
          })}
        </nav>
        <div className="collections-heading">
          <h2 className="section-label">Collections</h2>
        </div>
        <nav aria-label="Collections">
          {state.collections.map((collection) => (
            <CollectionRow key={collection.id} collection={collection} />
          ))}
          <button
            className="nav-item muted"
            onClick={() => state.setDialog({ type: 'collection' })}
          >
            <Plus size={18} />
            <span>New collection</span>
          </button>
        </nav>
      </div>
      <div className="sidebar-bottom">
        <button
          className={`nav-item ${state.page === 'privacy' ? 'active' : ''}`}
          onClick={() => state.setPage('privacy')}
        >
          <Database size={18} />
          <span>Privacy & storage</span>
        </button>
        <button
          className={`nav-item ${state.page === 'settings' ? 'active' : ''}`}
          onClick={() => state.setPage('settings')}
        >
          <Settings size={18} />
          <span>Settings</span>
        </button>
      </div>
    </aside>
  );
}
