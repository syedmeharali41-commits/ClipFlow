import { useEffect, useRef } from 'react';
import type { ButtonHTMLAttributes, ReactNode } from 'react';
import {
  Clipboard,
  Code2,
  FileImage,
  Files,
  Link2,
  Minus,
  Square,
  X,
  FileText,
  Check,
  AlertCircle,
} from 'lucide-react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { asset, native, windowAction } from '../lib/native';
import { report, useStore } from '../lib/store';
import type { Clip } from '../lib/types';
import brandIcon from '../assets/clipflow-logo.png';

export function IconButton({
  label,
  children,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button type="button" className="icon-button" title={label} aria-label={label} {...props}>
      {children}
    </button>
  );
}
export function ClipIcon({ clip, preview = false }: { clip: Clip; preview?: boolean }) {
  const src = asset(
    preview ? clip.image_path || clip.thumbnail : clip.thumbnail || clip.image_path,
  );
  if (clip.kind === 'image' && src)
    return (
      <img
        className="clip-thumbnail"
        src={src}
        alt={preview ? clip.title || 'Copied image' : ''}
        draggable={false}
        loading={preview ? 'lazy' : undefined}
        decoding="async"
      />
    );
  const Icon =
    { text: FileText, image: FileImage, link: Link2, code: Code2, files: Files }[clip.kind] ||
    FileText;
  return (
    <span className="clip-type-icon">
      <Icon size={25} strokeWidth={1.5} />
    </span>
  );
}
export function Logo() {
  return (
    <span className="brand">
      <img className="brand-icon" src={brandIcon} width={24} height={24} alt="" />
      <span>ClipFlow</span>
    </span>
  );
}
export function Titlebar() {
  const closeToTray = useStore((s) => s.settings.close_to_tray);
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div data-tauri-drag-region>
        <Logo />
      </div>
      <div className="window-controls">
        <IconButton
          label="Minimize window"
          disabled={!native}
          onClick={() => report(windowAction('minimize'))}
        >
          <Minus size={15} />
        </IconButton>
        <IconButton
          label="Maximize or restore window"
          disabled={!native}
          onClick={() => report(windowAction('toggleMaximize'))}
        >
          <Square size={12} />
        </IconButton>
        <IconButton
          label={closeToTray ? 'Close to tray' : 'Close window'}
          disabled={!native}
          onClick={() => report(windowAction('close'))}
        >
          <X size={17} />
        </IconButton>
      </div>
    </header>
  );
}
export function Shortcut({ children }: { children: ReactNode }) {
  return <kbd>{children}</kbd>;
}
export function Modal({
  title,
  children,
  close,
  wide = false,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
  wide?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const first = ref.current?.querySelector<HTMLElement>('input,textarea,select,button');
    first?.focus();
    const handler = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        close();
      }
      if (event.key === 'Tab') {
        const nodes = ref.current?.querySelectorAll<HTMLElement>(
          'button:not(:disabled),input:not(:disabled),textarea:not(:disabled),select:not(:disabled),[tabindex="0"]',
        );
        if (!nodes?.length) return;
        const first = nodes[0],
          last = nodes[nodes.length - 1];
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };
    document.addEventListener('keydown', handler, true);
    return () => {
      document.removeEventListener('keydown', handler, true);
      previous?.focus();
    };
  }, [close]);
  return (
    <motion.div
      className="modal-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={{ duration: reduced ? 0 : 0.14 }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby="dialog-title"
        className={`modal ${wide ? 'modal-wide' : ''}`}
      >
        <header>
          <h2 id="dialog-title">{title}</h2>
          <IconButton label="Close dialog" onClick={close}>
            <X size={18} />
          </IconButton>
        </header>
        {children}
      </div>
    </motion.div>
  );
}
export function Toast() {
  const notice = useStore((s) => s.notice);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(
      () => useStore.getState().clearNotice(),
      notice.error ? 10000 : notice.undo ? 10000 : 3500,
    );
    return () => clearTimeout(timer);
  }, [notice]);
  return (
    <AnimatePresence>
      {notice && (
        <motion.div
          key={notice.id}
          role={notice.error ? 'alert' : 'status'}
          className={`toast ${notice.error ? 'toast-error' : ''}`}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.14 }}
        >
          {notice.error ? <AlertCircle size={18} /> : <Check size={18} />}
          <span>{notice.text}</span>
          {notice.undo && (
            <button onClick={() => report(useStore.getState().undo(notice.undo!))}>Undo</button>
          )}
          <IconButton
            label="Dismiss notification"
            onClick={() => useStore.getState().clearNotice()}
          >
            <X size={16} />
          </IconButton>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
export function Empty({ filtered = false }: { filtered?: boolean }) {
  return (
    <div className="empty-state">
      <span className="empty-icon">
        <Clipboard size={30} strokeWidth={1.3} />
      </span>
      <h3>{filtered ? 'No matching clips' : 'A little space for everything you copy'}</h3>
      <p>
        {filtered
          ? 'Try a different search or remove a filter.'
          : native
            ? 'Copy text, images, links, or files. Your clipboard history will appear here.'
            : 'Open the ClipFlow desktop app to capture your clipboard. This browser preview has no access to your clipboard history.'}
      </p>
      {filtered && (
        <button
          className="button"
          onClick={() =>
            useStore
              .getState()
              .setFilters({ query: '', kind: 'all', source_app: '', from: '', to: '' })
          }
        >
          Clear filters
        </button>
      )}
    </div>
  );
}
