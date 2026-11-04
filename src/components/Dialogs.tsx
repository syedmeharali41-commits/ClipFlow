import { useCallback, useState } from 'react';
import { Plus, Save, Combine, Trash2 } from 'lucide-react';
import { useStore } from '../lib/store';
import { Modal } from './UI';
import { asset } from '../lib/native';
import { expandTemplate, placeholders } from '../lib/behavior';
import { performClip } from '../lib/actions';
import type { Dialog } from '../lib/types';

function DialogForm({ dialog, close }: { dialog: Exclude<Dialog, null>; close: () => void }) {
  const state = useStore();
  const clip = 'clip' in dialog ? dialog.clip : undefined;
  const collection = 'collection' in dialog ? dialog.collection : undefined;
  const [title, setTitle] = useState(clip?.title || collection?.name || '');
  const [text, setText] = useState(clip?.content_text || '');
  const [collectionId, setCollectionId] = useState(
    clip?.collection_id || state.filters.collection_id || '',
  );
  const [snippet, setSnippet] = useState(dialog.type === 'snippet' || clip?.is_snippet || false);
  const [separator, setSeparator] = useState('\n\n');
  const [values, setValues] = useState<Record<string, string>>({});
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setError('');
    setBusy(true);
    try {
      switch (dialog.type) {
        case 'collection':
          if (!title.trim()) throw new Error('Enter a collection name.');
          await state.mutate(dialog.collection ? 'rename_collection' : 'create_collection', {
            ...(dialog.collection ? { id: dialog.collection.id } : {}),
            name: title.trim(),
          });
          break;
        case 'delete-collection':
          await state.mutate('delete_collection', { id: dialog.collection.id });
          if (state.filters.collection_id === dialog.collection.id)
            state.setFilters({ collection_id: null });
          break;
        case 'edit':
        case 'snippet':
          if (!text.trim() && !clip?.image_path && !clip?.files?.length)
            throw new Error('Enter some content to save.');
          await state.mutate(clip ? 'save_clip' : 'create_clip', {
            ...(clip ? { id: clip.id } : {}),
            title: title.trim() || text.trim().split('\n')[0].slice(0, 80),
            ...(!clip ||
            (!['image', 'files'].includes(clip.kind) && text !== (clip.content_text || ''))
              ? { content_text: text }
              : {}),
            is_snippet: snippet,
            collection_id: collectionId || null,
          });
          break;
        case 'rename':
          if (!title.trim()) throw new Error('Enter a title.');
          await state.mutate('save_clip', { id: dialog.clip!.id, title: title.trim() });
          break;
        case 'merge':
          await state.mutate('merge_clips', { ids: dialog.ids, separator });
          state.setChecked([]);
          break;
        case 'template':
          await performClip(
            dialog.clip,
            dialog.action,
            expandTemplate(dialog.clip.content_text || '', values),
            dialog.expectedQueueHead,
          );
          break;
        case 'confirm-clear':
          await state.mutate('clear_history', { include_pinned: false });
          break;
      }
      close();
      if (dialog.type !== 'template')
        state.notify(
          dialog.type === 'confirm-clear'
            ? 'Unpinned history cleared'
            : dialog.type === 'delete-collection'
              ? 'Collection deleted. Clips kept in All clips.'
              : 'Saved',
        );
    } catch (e) {
      setError(String(e).replace(/^Error:\s*/, ''));
    } finally {
      setBusy(false);
    }
  };
  const names: Record<Exclude<Dialog, null>['type'], string> = {
    edit: 'Edit clip',
    snippet: 'New snippet',
    rename: 'Rename clip',
    collection: collection ? 'Rename collection' : 'New collection',
    'delete-collection': 'Delete collection?',
    merge: 'Merge clips',
    template: 'Fill in your snippet',
    zoom: 'Image preview',
    'confirm-clear': 'Clear unpinned history?',
  };
  if (dialog.type === 'zoom')
    return (
      <Modal title={dialog.clip.title} close={close} wide>
        <div className="zoom-image">
          <img
            src={asset(dialog.clip.image_path || dialog.clip.thumbnail)}
            alt={dialog.clip.title}
          />
        </div>
        <p className="modal-hint">
          {dialog.clip.width} × {dialog.clip.height} pixels · Scroll to inspect the original image.
        </p>
      </Modal>
    );
  return (
    <Modal
      title={names[dialog.type]}
      close={close}
      wide={dialog.type === 'edit' || dialog.type === 'snippet'}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        {['edit', 'snippet', 'rename', 'collection'].includes(dialog.type) && (
          <label>
            {dialog.type === 'collection' ? 'Collection name' : 'Title'}
            <input
              autoFocus
              maxLength={200}
              required={dialog.type === 'collection' || dialog.type === 'rename'}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={
                dialog.type === 'collection'
                  ? 'e.g. Client replies'
                  : 'Give this clip a useful name'
              }
            />
          </label>
        )}
        {['edit', 'snippet'].includes(dialog.type) && (
          <>
            {(!clip || !['image', 'files'].includes(clip.kind)) && (
              <label>
                Content
                <textarea
                  aria-label="Content"
                  rows={10}
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  required
                  placeholder="Write a reusable reply, note, or code snippet…"
                  spellCheck={clip?.kind !== 'code'}
                />
              </label>
            )}
            <div className="form-row">
              <label>
                Collection
                <select value={collectionId} onChange={(e) => setCollectionId(e.target.value)}>
                  <option value="">No collection</option>
                  {state.collections.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
              {(!clip || !['image', 'files'].includes(clip.kind)) && (
                <label className="check-label">
                  <input
                    type="checkbox"
                    checked={snippet}
                    onChange={(e) => setSnippet(e.target.checked)}
                  />
                  Save as snippet
                </label>
              )}
            </div>
            {snippet && (
              <p className="modal-hint">
                Use {'{{name}}'} or {'{{company}}'} for fields to fill in before copying or pasting.
              </p>
            )}
          </>
        )}
        {dialog.type === 'delete-collection' && (
          <p>Delete “{dialog.collection.name}”? Its clips will stay in All clips.</p>
        )}
        {dialog.type === 'confirm-clear' && (
          <p>
            This permanently removes unpinned history. Pinned clips and reusable snippets are kept.
            Export a backup first if you want to keep them.
          </p>
        )}
        {dialog.type === 'merge' && (
          <>
            <p>
              Combine {dialog.ids.length} selected clips in selection order into a new text clip.
              The originals are kept.
            </p>
            <label>
              Between clips
              <select value={separator} onChange={(e) => setSeparator(e.target.value)}>
                <option value={'\n\n'}>Blank line</option>
                <option value={'\n'}>New line</option>
                <option value=", ">Comma</option>
                <option value=" ">Space</option>
              </select>
            </label>
          </>
        )}
        {dialog.type === 'template' && (
          <>
            <p className="modal-hint">{dialog.clip.title}</p>
            {placeholders(dialog.clip.content_text || '').map((field) => (
              <label key={field}>
                {field}
                <input
                  required
                  value={values[field] || ''}
                  onChange={(e) => setValues((old) => ({ ...old, [field]: e.target.value }))}
                />
              </label>
            ))}
            <div className="template-preview">
              {(dialog.clip.content_text || '').replace(
                /\{\{\s*([\w .-]+?)\s*\}\}/g,
                (match, key: string) => values[key.trim()] || match,
              )}
            </div>
          </>
        )}
        {error && (
          <p className="form-error" role="alert">
            {error}
          </p>
        )}
        <div className="modal-actions">
          <button type="button" className="button" onClick={close}>
            Cancel
          </button>
          <button
            type="submit"
            className={`button ${dialog.type === 'delete-collection' || dialog.type === 'confirm-clear' ? 'danger' : 'primary'}`}
            disabled={busy}
          >
            {busy ? (
              'Working…'
            ) : (
              <>
                {dialog.type === 'merge' ? (
                  <Combine size={16} />
                ) : dialog.type === 'delete-collection' || dialog.type === 'confirm-clear' ? (
                  <Trash2 size={16} />
                ) : dialog.type === 'snippet' || dialog.type === 'collection' ? (
                  <Plus size={16} />
                ) : (
                  <Save size={16} />
                )}
                {dialog.type === 'template'
                  ? dialog.action === 'copy'
                    ? 'Copy snippet'
                    : 'Paste snippet'
                  : dialog.type === 'merge'
                    ? 'Merge clips'
                    : dialog.type === 'delete-collection'
                      ? 'Delete collection'
                      : dialog.type === 'confirm-clear'
                        ? 'Clear history'
                        : 'Save'}
              </>
            )}
          </button>
        </div>
      </form>
    </Modal>
  );
}
export default function Dialogs() {
  const dialog = useStore((s) => s.dialog);
  const close = useCallback(() => useStore.getState().setDialog(null), []);
  return dialog ? (
    <DialogForm
      key={
        dialog.type +
        ('clip' in dialog
          ? dialog.clip?.id || ''
          : 'collection' in dialog
            ? dialog.collection?.id || ''
            : '')
      }
      dialog={dialog}
      close={close}
    />
  ) : null;
}
