import { useEffect, useMemo, useState } from 'react';
import type { MouseEvent } from 'react';
import DOMPurify from 'dompurify';
import {
  Clipboard,
  Copy,
  Pin,
  Pencil,
  MoreHorizontal,
  Trash2,
  ExternalLink,
  ChevronDown,
  Download,
  Code2,
  ZoomIn,
  Folder,
  File,
  FileText,
  Monitor,
  ListOrdered,
  RefreshCw,
} from 'lucide-react';
import { format } from 'date-fns';
import { asset } from '../lib/native';
import { nativeAction, performClip, performPaste } from '../lib/actions';
import { formatBytes } from '../lib/behavior';
import { report, selectedClip, useStore } from '../lib/store';
import { IconButton } from './UI';
import type { Clip, PasteMode } from '../lib/types';

function cleanHtml(html: string) {
  const clean = DOMPurify.sanitize(html, {
    FORBID_TAGS: [
      'style',
      'iframe',
      'object',
      'embed',
      'form',
      'input',
      'video',
      'audio',
      'svg',
      'math',
      'map',
      'area',
    ],
    FORBID_ATTR: ['style', 'srcset'],
  });
  const doc = new DOMParser().parseFromString(clean, 'text/html');
  doc.querySelectorAll('img').forEach((img) => {
    if (!/^data:image\/(png|jpeg|gif|webp);/i.test(img.getAttribute('src') || '')) img.remove();
  });
  return doc.body.innerHTML;
}
export function ClipContent({ clip }: { clip: Clip }) {
  const [plain, setPlain] = useState(false);
  const html = useMemo(
    () => (clip.content_html ? cleanHtml(clip.content_html) : ''),
    [clip.content_html],
  );
  const [code, setCode] = useState('');
  const openPreviewLink = (event: MouseEvent<HTMLDivElement>) => {
    const anchor = (event.target as HTMLElement).closest('a');
    if (!anchor) return;
    event.preventDefault();
    if (!/^https?:\/\//i.test(anchor.getAttribute('href') || '')) {
      useStore.getState().notify('Only http and https links can be opened.', true);
      return;
    }
    report(nativeAction('open_link', { url: anchor.href }));
  };
  useEffect(() => {
    let active = true;
    if (clip.kind === 'code')
      void import('../lib/highlight').then((module) => {
        if (active) setCode(module.highlight(clip.content_text || ''));
      });
    return () => {
      active = false;
    };
  }, [clip.content_text, clip.kind]);
  if (clip.kind === 'image')
    return (
      <button
        className="image-preview"
        onClick={() => useStore.getState().setDialog({ type: 'zoom', clip })}
        aria-label="Zoom image"
      >
        {asset(clip.image_path || clip.thumbnail) ? (
          <img src={asset(clip.image_path || clip.thumbnail)} alt={clip.title} />
        ) : (
          <span>Image file is unavailable</span>
        )}
        <span className="image-zoom">
          <ZoomIn size={16} />
          View full image
        </span>
      </button>
    );
  if (clip.kind === 'files')
    return (
      <div className="file-preview">
        {clip.files?.map((path, index) => (
          <div key={`${path}-${index}`}>
            <File size={22} />
            <span>
              <strong>{path.split(/[\\/]/).pop()}</strong>
              <small>{path}</small>
            </span>
            <IconButton
              label={`Show ${path.split(/[\\/]/).pop()} in folder`}
              onClick={() =>
                report(nativeAction('open_folder', { path: path.replace(/[\\/][^\\/]+$/, '') }))
              }
            >
              <Folder size={17} />
            </IconButton>
          </div>
        ))}
      </div>
    );
  if (clip.kind === 'link') {
    let domain = '';
    try {
      domain = new URL(clip.content_text || '').hostname;
    } catch {
      domain = 'Saved link';
    }
    return (
      <div className="link-preview">
        <span className="link-monogram">
          {clip.link_icon && /^data:image\/png;base64,/i.test(clip.link_icon) ? (
            <img className="link-favicon" src={clip.link_icon} alt="" />
          ) : (
            <ExternalLink size={26} />
          )}
        </span>
        <strong>{clip.title}</strong>
        <p>{domain}</p>
        <a
          href={clip.content_text || '#'}
          onClick={(e) => {
            e.preventDefault();
            report(nativeAction('open_link', { url: clip.content_text }));
          }}
        >
          {clip.content_text}
        </a>
        <button
          className="button"
          onClick={() => report(nativeAction('open_link', { url: clip.content_text }))}
        >
          <ExternalLink size={16} />
          Open link
        </button>
        <LinkMetadata clip={clip} />
      </div>
    );
  }
  return (
    <>
      <div className="content-box">
        {clip.kind === 'code' ? (
          <pre className="code-preview">
            {code ? (
              <code className="hljs" dangerouslySetInnerHTML={{ __html: code }} />
            ) : (
              <code>{clip.content_text}</code>
            )}
          </pre>
        ) : html && !plain ? (
          <div
            className="rich-preview"
            dangerouslySetInnerHTML={{ __html: html }}
            onClick={openPreviewLink}
            onAuxClick={openPreviewLink}
          />
        ) : (
          <div className="text-preview">
            {clip.content_text || 'This clip contains formatted content without plain text.'}
          </div>
        )}
      </div>
      {html && (
        <button className="text-button format-toggle" onClick={() => setPlain(!plain)}>
          {plain ? 'Show original formatting' : 'Show plain text'}
        </button>
      )}
    </>
  );
}
function LinkMetadata({ clip }: { clip: Clip }) {
  const enabled = useStore((s) => s.settings.link_metadata);
  const [busy, setBusy] = useState(false);
  return enabled ? (
    <button
      className="text-button"
      disabled={busy}
      onClick={() => {
        setBusy(true);
        report(
          nativeAction('fetch_link_metadata', { id: clip.id })
            .then(() => useStore.getState().refresh())
            .finally(() => setBusy(false)),
        );
      }}
    >
      <RefreshCw size={14} />
      {busy ? 'Fetching title…' : 'Fetch page title'}
    </button>
  ) : (
    <span className="settings-note">
      Link titles are not fetched. Enable this in Capture rules.
    </span>
  );
}
export function PasteButton({ clip }: { clip?: Clip }) {
  const target = useStore((s) => s.target);
  const hasQueue = useStore((s) => s.settings.sequential_paste && s.queue.length > 0);
  const queuePending = useStore((s) => s.queuePending);
  const [busy, setBusy] = useState(false);
  const enabled = !!clip || hasQueue || queuePending;
  const action = async (mode: PasteMode) => {
    if (!enabled || busy) return;
    setBusy(true);
    try {
      await performPaste(clip ? { ...clip } : undefined, mode);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="paste-split">
      <button
        className="button primary"
        disabled={!enabled || busy}
        onClick={() => report(action('original'))}
      >
        <ExternalLink size={17} />
        <span>{busy ? 'Pasting…' : `Paste to ${target}`}</span>
      </button>
      <details className="paste-menu">
        <summary aria-label="Paste options" aria-disabled={!enabled}>
          <ChevronDown size={17} />
        </summary>
        <div className="popover above">
          <button disabled={!enabled || busy} onClick={() => report(action('plain'))}>
            <FileText size={16} />
            Paste as plain text
          </button>
          <button disabled={!enabled || busy} onClick={() => report(action('original'))}>
            <Clipboard size={16} />
            Paste original format
          </button>
          <button disabled={!enabled || busy} onClick={() => report(action('enter'))}>
            <ExternalLink size={16} />
            Paste and press Enter
          </button>
        </div>
      </details>
    </div>
  );
}
export default function Preview() {
  const state = useStore();
  const clip = selectedClip(state);
  if (!clip)
    return (
      <section className="preview-column preview-empty" aria-label="Clip preview">
        <div>
          <Clipboard size={38} strokeWidth={1.15} />
          <h2>Keep your flow.</h2>
          <p>
            Select a clip to see the full content,
            <br />
            or copy something to get started.
          </p>
        </div>
        <span className="local-note">
          <Monitor size={15} />
          Stored on this device
        </span>
      </section>
    );
  const title = { text: 'Text', code: 'Code', image: 'Image', link: 'Link', files: 'Files' }[
    clip.kind
  ];
  const queue = async () => {
    await state.setQueue(state.queue.includes(clip.id) ? state.queue : [...state.queue, clip.id]);
    state.notify('Added to paste queue');
  };
  return (
    <section className="preview-column" aria-label="Clip preview">
      <div className="preview-toolbar">
        <span className="breadcrumb">
          {title}
          <span>/</span>Preview
        </span>
        <div className="preview-actions">
          <button
            className={`text-button ${clip.pinned ? 'accent-text' : ''}`}
            onClick={() => report(state.mutate('toggle_pin', { id: clip.id }))}
          >
            <Pin size={16} />
            {clip.pinned ? 'Pinned' : 'Pin'}
          </button>
          <button className="text-button" onClick={() => state.setDialog({ type: 'edit', clip })}>
            <Pencil size={16} />
            Edit
          </button>
          <details className="preview-more">
            <summary>
              <MoreHorizontal size={17} />
              <span>More</span>
            </summary>
            <div className="popover">
              <button onClick={() => state.setDialog({ type: 'rename', clip })}>
                <Pencil size={15} />
                Rename
              </button>
              <button
                onClick={() => report(performClip(clip, 'copy', clip.content_text || ''))}
                disabled={!clip.content_text}
              >
                <Copy size={15} />
                Copy as plain text
              </button>
              {!clip.is_snippet && (
                <button
                  disabled={!clip.content_text}
                  onClick={() =>
                    report(
                      state
                        .mutate('save_clip', { id: clip.id, is_snippet: true })
                        .then(() => state.notify('Saved to snippets')),
                    )
                  }
                >
                  <Code2 size={15} />
                  Save as snippet
                </button>
              )}
              {clip.kind === 'image' && (
                <button onClick={() => report(nativeAction('save_image', { id: clip.id }))}>
                  <Download size={15} />
                  Save image as…
                </button>
              )}
              {clip.kind === 'link' && (
                <button
                  onClick={() => report(nativeAction('open_link', { url: clip.content_text }))}
                >
                  <ExternalLink size={15} />
                  Open link
                </button>
              )}
              {state.settings.sequential_paste && (
                <button onClick={() => report(queue())}>
                  <ListOrdered size={15} />
                  Add to paste queue
                </button>
              )}
              <label>
                Move to collection
                <select
                  value={clip.collection_id || ''}
                  onChange={(e) =>
                    report(
                      state.mutate('move_clips', {
                        ids: [clip.id],
                        collection_id: e.target.value || null,
                      }),
                    )
                  }
                >
                  <option value="">No collection</option>
                  {state.collections.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
              <button className="danger-text" onClick={() => report(state.remove([clip.id]))}>
                <Trash2 size={15} />
                Delete
              </button>
            </div>
          </details>
        </div>
      </div>
      <div className="preview-scroll">
        <h2 className="preview-title">{clip.title || 'Untitled clip'}</h2>
        <ClipContent key={clip.id} clip={clip} />
        <dl className="metadata">
          <div>
            <dt>Source app</dt>
            <dd>
              {clip.source_icon ? (
                <img className="source-icon" src={asset(clip.source_icon)} alt="" />
              ) : (
                <Monitor size={17} />
              )}
              <span title={clip.source_title || undefined}>{clip.source_app || 'Unknown app'}</span>
            </dd>
          </div>
          <div>
            <dt>Collection</dt>
            <dd>
              <Folder size={17} />
              <select
                aria-label="Clip collection"
                value={clip.collection_id || ''}
                onChange={(event) =>
                  report(
                    state.mutate('move_clips', {
                      ids: [clip.id],
                      collection_id: event.target.value || null,
                    }),
                  )
                }
              >
                <option value="">No collection</option>
                {state.collections.map((c) => (
                  <option value={c.id} key={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </dd>
          </div>
          <div className="extra-meta">
            <dt>Captured</dt>
            <dd>
              {isNaN(Date.parse(clip.created_at))
                ? 'Unknown'
                : format(new Date(clip.created_at), 'MMM d, yyyy · h:mm a')}
            </dd>
          </div>
          <div className="extra-meta">
            <dt>Size</dt>
            <dd>
              {formatBytes(clip.size_bytes)}
              {clip.kind === 'image' && clip.width && clip.height
                ? ` · ${clip.width} × ${clip.height}`
                : ''}
            </dd>
          </div>
          {clip.use_count > 0 && (
            <div className="extra-meta">
              <dt>Used</dt>
              <dd>
                {clip.use_count} {clip.use_count === 1 ? 'time' : 'times'}
              </dd>
            </div>
          )}
          {clip.is_snippet && (
            <div>
              <dt>Snippet</dt>
              <dd>
                <Code2 size={17} />
                Reusable template
              </dd>
            </div>
          )}
        </dl>
      </div>
      <div className="preview-bottom">
        <button
          className="button copy-button"
          onClick={() => report(performClip({ ...clip }, 'copy'))}
        >
          <Clipboard size={17} />
          Copy
        </button>
        <PasteButton clip={clip} />
      </div>
    </section>
  );
}
