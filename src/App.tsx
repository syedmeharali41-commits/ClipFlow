import { useEffect } from 'react';
import { PanelsTopLeft, X, Play, Pause, Monitor, AlertCircle } from 'lucide-react';
import Sidebar from './components/Sidebar';
import ClipList, { FilterChips, SearchBox, VirtualClipList } from './components/ClipList';
import Preview from './components/Preview';
import SettingsPage from './components/Settings';
import Dialogs from './components/Dialogs';
import { IconButton, Logo, Shortcut, Titlebar, Toast } from './components/UI';
import { useStore, report, selectedClip } from './lib/store';
import { command, native, quick, subscribe, targetLabel } from './lib/native';
import { isEditor, queueIds, quickIndex } from './lib/behavior';
import { nativeAction, performClip, performPaste } from './lib/actions';
import type { Clip } from './lib/types';

function pasteNumberedResult(number: number) {
  if (!Number.isInteger(number) || number < 1 || number > 9) return;
  const state = useStore.getState();
  if (state.dialog) return;
  const typed =
    (document.getElementById('clip-search') as HTMLInputElement | null)?.value ??
    state.filters.query;
  if (state.loading || typed !== state.filters.query) {
    if (typed !== state.filters.query) state.setFilters({ query: typed });
    state.notify('Search is updating. Choose a result when ready.');
    return;
  }
  const clip = state.clips[number - 1];
  if (clip) report(performClip({ ...clip }, 'original'));
}

function QuickPaste() {
  const state = useStore();
  return (
    <main className="quick-window">
      <header className="quick-header" data-tauri-drag-region>
        <Logo />
        <button
          className="open-library"
          aria-label="Open library"
          title="Open library"
          onClick={() => report(nativeAction('open_library'))}
        >
          <PanelsTopLeft size={17} strokeWidth={1.8} />
          Library
        </button>
        <IconButton
          className="icon-button quick-capture"
          label={state.paused ? 'Resume capture' : 'Pause capture'}
          aria-pressed={state.paused}
          onClick={() => report(state.setPaused(!state.paused))}
        >
          {state.paused ? <Play size={17} strokeWidth={2} /> : <Pause size={17} strokeWidth={2} />}
        </IconButton>
        <IconButton
          className="icon-button quick-close"
          label="Close quick paste"
          onClick={() => report(nativeAction('hide_quickpaste'))}
        >
          <X size={19} strokeWidth={2} />
        </IconButton>
      </header>
      <div className="quick-search">
        <SearchBox quick />
        <FilterChips quick />
      </div>
      <div className="quick-list-heading">
        <span>{state.filters.query ? 'Results' : 'Recent'}</span>
        <span>
          {state.settings.sequential_paste && state.queue.length ? (
            <button
              className="text-button"
              aria-label="Clear paste queue"
              onClick={() => report(state.setQueue([]))}
            >
              Queue {state.queue.length} · Clear
            </button>
          ) : state.total ? (
            state.total.toLocaleString()
          ) : (
            ''
          )}
        </span>
      </div>
      <VirtualClipList quick />
    </main>
  );
}
function useKeyboard() {
  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return;
      const state = useStore.getState();
      if (state.dialog) return;
      const editor = isEditor(event.target),
        search = event.target instanceof HTMLElement && event.target.id === 'clip-search';
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        if (state.page !== 'library') state.setPage('library');
        setTimeout(() => {
          const input = document.getElementById('clip-search') as HTMLInputElement | null;
          input?.focus();
          input?.select();
        }, 0);
        return;
      }
      if (event.key === 'Escape') {
        const open = document.querySelectorAll<HTMLDetailsElement>('details[open]');
        if (open.length) {
          event.preventDefault();
          open.forEach((d) => (d.open = false));
          return;
        }
        if (state.checked.length) {
          state.setChecked([]);
          event.preventDefault();
          return;
        }
        if (state.filters.query || (search && (event.target as HTMLInputElement).value)) {
          state.setFilters({ query: '' });
          event.preventDefault();
          return;
        }
        if (quick) {
          event.preventDefault();
          report(nativeAction('hide_quickpaste'));
        }
        return;
      }
      if (state.page !== 'library' || (editor && !search)) return;
      if (
        event.key === 'Enter' &&
        event.target instanceof HTMLElement &&
        event.target.closest('button, a, summary, [role="button"]')
      )
        return;
      const listFocused =
        event.target instanceof HTMLElement && !!event.target.closest('[data-clip-list]');
      const index = quickIndex(event.key, event.altKey, event.ctrlKey, event.metaKey);
      if (quick && index !== null && state.directShortcuts.includes(index + 1)) {
        event.preventDefault();
        return;
      }
      const queuedEnter =
        event.key === 'Enter' &&
        !event.ctrlKey &&
        !event.metaKey &&
        state.settings.sequential_paste &&
        state.queue.length > 0;
      const listPasteKey =
        (quick && index !== null) ||
        (event.key === 'Enter' && (search || listFocused || event.target === document.body));
      const typedQuery =
        (document.getElementById('clip-search') as HTMLInputElement | null)?.value ??
        state.filters.query;
      if (listPasteKey && !queuedEnter && (state.loading || typedQuery !== state.filters.query)) {
        event.preventDefault();
        if (typedQuery !== state.filters.query) state.setFilters({ query: typedQuery });
        state.notify('Search is updating. Choose a result when ready.');
        return;
      }
      if (event.repeat && (index !== null || ['Enter', 'Delete', 'p', 'P'].includes(event.key)))
        return;
      if (quick && index !== null && state.clips[index]) {
        event.preventDefault();
        report(performClip({ ...state.clips[index] }, 'original'));
        return;
      }
      if (!search && !listFocused && event.target !== document.body) return;
      if (
        (event.key === 'ArrowDown' || event.key === 'ArrowUp') &&
        !event.altKey &&
        !event.ctrlKey &&
        !event.metaKey
      ) {
        if (!state.clips.length) return;
        event.preventDefault();
        const current = state.clips.findIndex((clip) => clip.id === state.selectedId);
        const next = Math.max(
          0,
          Math.min(state.clips.length - 1, current + (event.key === 'ArrowDown' ? 1 : -1)),
        );
        state.select(state.clips[next].id);
        if (next >= state.clips.length - 4) void state.loadMore();
        return;
      }
      const clip = selectedClip(state);
      if (
        event.key === 'Enter' &&
        !event.altKey &&
        !event.shiftKey &&
        (clip || state.queue.length)
      ) {
        event.preventDefault();
        if (event.ctrlKey || event.metaKey) {
          if (clip) report(performClip({ ...clip }, 'copy'));
        } else report(performPaste(clip ? { ...clip } : undefined, 'original'));
        return;
      }
      if (editor || !listFocused || event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key === 'Delete' && clip) {
        event.preventDefault();
        report(state.remove(state.checked.length ? [...state.checked] : [clip.id]));
      }
      if (event.key.toLowerCase() === 'p' && clip) {
        event.preventDefault();
        report(state.mutate('toggle_pin', { id: clip.id }));
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, []);
}
function useTheme() {
  const settings = useStore((s) => s.settings);
  useEffect(() => {
    const media = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => {
      document.documentElement.dataset.theme =
        settings.theme === 'system' ? (media.matches ? 'dark' : 'light') : settings.theme;
      document.documentElement.style.fontSize = `${settings.font_size}px`;
      document.documentElement.style.colorScheme =
        document.documentElement.dataset.theme || 'light';
    };
    apply();
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [settings.theme, settings.font_size]);
}
export default function App() {
  const page = useStore((s) => s.page);
  const hotkey = useStore((s) => s.settings.hotkey);
  const nativeError = useStore((s) => s.nativeError);
  useKeyboard();
  useTheme();
  useEffect(() => {
    void useStore.getState().initialize();
    let disposed = false;
    const cleanup: (() => void)[] = [];
    const add = (name: string, fn: (payload: unknown) => void) => {
      void subscribe(name, fn)
        .then((unsubscribe) => {
          if (disposed) unsubscribe();
          else cleanup.push(unsubscribe);
        })
        .catch((error) => useStore.getState().notify(String(error), true));
    };
    add('data-changed', () => report(useStore.getState().refresh()));
    add('capture-state', (payload) => {
      const data = payload as { paused?: boolean } | boolean;
      useStore.setState({ paused: typeof data === 'boolean' ? data : !!data?.paused });
    });
    add('quickpaste-opened', (payload) => {
      const data = payload as { target_app?: unknown };
      if (data?.target_app) useStore.getState().setTarget(targetLabel(data.target_app));
      useStore.getState().setFilters({ query: '' });
      setTimeout(() => document.getElementById('clip-search')?.focus(), 0);
    });
    add('settings-open', () => useStore.getState().setPage('settings'));
    add('native-error', (payload) => useStore.getState().notify(String(payload), true));
    add('capture-error', (payload) => useStore.getState().notify(String(payload), true));
    add('queue-changed', (payload) => {
      try {
        useStore.getState().syncQueue(queueIds(payload));
      } catch (error) {
        useStore.getState().notify(String(error), true);
      }
    });
    add('numbered-paste', (payload) => {
      if (quick) pasteNumberedResult(Number((payload as { number?: unknown })?.number));
    });
    add('numbered-template', (payload) => {
      if (!quick || useStore.getState().dialog) return;
      const id = (payload as { id?: unknown })?.id;
      if (!/^\d+$/.test(String(id))) return;
      report(
        command<Clip>('get_clip', { id: String(id) }).then((clip) => performClip(clip, 'original')),
      );
    });
    if (quick) {
      setTimeout(() => document.getElementById('clip-search')?.focus(), 0);
      if (native)
        void command('get_target')
          .then((target) => useStore.getState().setTarget(targetLabel(target)))
          .catch(() => {});
    }
    const onClick = (event: MouseEvent) =>
      document.querySelectorAll<HTMLDetailsElement>('details[open]').forEach((details) => {
        if (!details.contains(event.target as Node)) details.open = false;
      });
    document.addEventListener('click', onClick);
    return () => {
      disposed = true;
      cleanup.forEach((fn) => fn());
      document.removeEventListener('click', onClick);
    };
  }, []);
  return (
    <div className={`app-shell ${quick ? 'quick-shell' : ''}`}>
      {quick ? (
        <QuickPaste />
      ) : (
        <>
          <Titlebar />
          {nativeError && (
            <div className="native-error" role="alert">
              <AlertCircle size={16} />
              <span>Clipboard capture needs attention: {nativeError}</span>
            </div>
          )}
          <div className="workspace">
            <Sidebar />
            {page === 'library' ? (
              <>
                <ClipList />
                <Preview />
              </>
            ) : (
              <SettingsPage key={page} privacy={page === 'privacy'} />
            )}
          </div>
          <footer className="app-footer">
            <span>
              <Monitor size={13} />
              Stored on this device
            </span>
            <div>
              <button onClick={() => report(nativeAction('show_quickpaste'))}>
                <Shortcut>{hotkey.replace(/\+/g, ' + ')}</Shortcut>Quick paste
              </button>
              <span className="footer-divider" />
              <button
                onClick={() => {
                  useStore.getState().setPage('library');
                  setTimeout(() => document.getElementById('clip-search')?.focus(), 0);
                }}
              >
                <Shortcut>Ctrl + K</Shortcut>Search
              </button>
            </div>
          </footer>
        </>
      )}
      <Dialogs />
      <Toast />
    </div>
  );
}
