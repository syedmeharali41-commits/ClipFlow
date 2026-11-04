import { useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import {
  ArrowLeft,
  Monitor,
  Moon,
  Sun,
  Settings2,
  Keyboard,
  Palette,
  Clipboard,
  Shield,
  Database,
  Info,
  Download,
  Upload,
  Folder,
  RefreshCw,
  Trash2,
  Lock,
  Check,
} from 'lucide-react';
import { report, useStore } from '../lib/store';
import { command, native } from '../lib/native';
import { nativeAction } from '../lib/actions';
import { formatBytes } from '../lib/behavior';
import type { Settings } from '../lib/types';
import brandIcon from '../assets/clipflow-logo.png';

type Section = 'general' | 'hotkeys' | 'appearance' | 'capture' | 'privacy' | 'storage' | 'about';
function SettingRow({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <div className="setting-row">
      <div>
        <h3>{title}</h3>
        {description && <p>{description}</p>}
      </div>
      <div className="setting-control">{children}</div>
    </div>
  );
}
function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      className={`switch ${checked ? 'on' : ''}`}
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
    >
      <span />
    </button>
  );
}
interface Storage {
  total_clips: number;
  total_images: number;
  db_size_bytes: number;
  wal_size_bytes?: number;
  shm_size_bytes?: number;
  preserved_database_size_bytes?: number;
  imports_size_bytes?: number;
  history_size_bytes?: number;
  backups_size_bytes?: number;
  cache_size_bytes?: number;
  folders?: Record<string, string>;
  images_size_bytes: number;
  total_size_bytes: number;
  storage_path: string;
  breakdown: Record<string, { count: number; bytes: number }>;
  trash_count: number;
}
export function StoragePanel() {
  const count = useStore((s) => s.counts.all);
  const [info, setInfo] = useState<Storage | null>(null);
  const [error, setError] = useState('');
  const [working, setWorking] = useState(false);
  const [exportingHistory, setExportingHistory] = useState(false);
  const refresh = async () => {
    try {
      setInfo(await command<Storage>('storage_info'));
      setError('');
    } catch (e) {
      setError(String(e).replace(/^Error:\s*/, ''));
    }
  };
  useEffect(() => {
    if (native) void refresh();
  }, [count]);
  const cleanup = async () => {
    setWorking(true);
    try {
      await nativeAction('cleanup');
      await refresh();
    } finally {
      setWorking(false);
    }
  };
  return (
    <>
      <div className="storage-summary">
        <div>
          <Database size={22} />
          <strong>{info ? formatBytes(info.total_size_bytes) : '—'}</strong>
          <span>Used on this device</span>
        </div>
        <div>
          <Clipboard size={22} />
          <strong>{info?.total_clips.toLocaleString() ?? '—'}</strong>
          <span>Saved clips</span>
        </div>
        <div>
          <Folder size={22} />
          <strong>{info ? formatBytes(info.images_size_bytes) : '—'}</strong>
          <span>Image files</span>
        </div>
      </div>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {!native && (
        <p className="settings-note">Storage information is available in the desktop app.</p>
      )}
      {info && (
        <div className="storage-breakdown">
          <h3>Storage breakdown</h3>
          {Object.entries(info.breakdown).map(([kind, data]) => (
            <div key={kind}>
              <span className="capitalize">{kind}</span>
              <span>{data.count.toLocaleString()} clips</span>
              <strong>{formatBytes(data.bytes)}</strong>
            </div>
          ))}
          <div>
            <span>Database</span>
            <span />
            <strong>{formatBytes(info.db_size_bytes)}</strong>
          </div>
          {[
            {
              label: 'Database journal',
              bytes: (info.wal_size_bytes || 0) + (info.shm_size_bytes || 0),
            },
            { label: 'Preserved database backups', bytes: info.preserved_database_size_bytes || 0 },
            { label: 'Preserved import sources', bytes: info.imports_size_bytes || 0 },
            { label: 'Readable history', bytes: info.history_size_bytes || 0 },
            { label: 'Saved backups', bytes: info.backups_size_bytes || 0 },
            { label: 'App cache', bytes: info.cache_size_bytes || 0 },
          ]
            .filter((row) => row.bytes > 0)
            .map((row) => (
              <div key={row.label}>
                <span>{row.label}</span>
                <span />
                <strong>{formatBytes(row.bytes)}</strong>
              </div>
            ))}
          <p className="storage-path" title={info.storage_path}>
            {info.storage_path}
          </p>
        </div>
      )}
      {info?.folders && (
        <details className="storage-layout">
          <summary>How your data is arranged</summary>
          <dl>
            {Object.entries(info.folders).map(([name, path]) => (
              <div key={name}>
                <dt className="capitalize">{name}</dt>
                <dd title={path}>{path.slice(info.storage_path.length + 1)}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
      <SettingRow
        title="Organized history"
        description="Export every saved clip into a searchable page arranged by date. Saves history/index.html in your data folder. This readable copy is unencrypted; export again to update it."
      >
        <button
          className="button"
          disabled={!native || exportingHistory}
          onClick={() => {
            setExportingHistory(true);
            report(
              nativeAction('export_readable_history', { open: true })
                .then(refresh)
                .finally(() => setExportingHistory(false)),
            );
          }}
        >
          <Clipboard size={16} />
          {exportingHistory ? 'Exporting…' : 'Export readable history'}
        </button>
      </SettingRow>
      <SettingRow
        title="Clean up storage"
        description="Apply retention rules and remove deleted clips and unreferenced image files."
      >
        <button className="button" disabled={working} onClick={() => report(cleanup())}>
          <RefreshCw size={16} />
          {working ? 'Cleaning…' : 'Clean up now'}
        </button>
      </SettingRow>
      <SettingRow
        title="Clear unpinned history"
        description="Keep pinned clips and reusable snippets. Export a backup before clearing."
      >
        <button
          className="button danger-text"
          onClick={() => useStore.getState().setDialog({ type: 'confirm-clear' })}
        >
          <Trash2 size={16} />
          Clear history
        </button>
      </SettingRow>
      <SettingRow
        title="Open storage folder"
        description="One folder for your database, images, readable history, backups, settings and cache."
      >
        <button
          className="button"
          onClick={() =>
            report(nativeAction('open_folder', info ? { path: info.storage_path } : {}))
          }
        >
          <Folder size={16} />
          Open folder
        </button>
      </SettingRow>
      <SettingRow
        title="Backup & restore"
        description="Export JSON or a ZIP backup including images. Import ClipFlow backups or supported legacy JSON."
      >
        <div className="button-row">
          <button className="button" onClick={() => report(nativeAction('export_data'))}>
            <Download size={16} />
            Export
          </button>
          <button
            className="button"
            onClick={() => report(nativeAction('import_data').then(refresh))}
          >
            <Upload size={16} />
            Import
          </button>
        </div>
      </SettingRow>
      <SettingRow
        title="Uninstall ClipFlow"
        description="Open Windows Installed apps and choose ClipFlow. The setup installer can also remove your data when you select Remove app data; keeping it lets you reinstall later."
      >
        <button
          className="button"
          disabled={!native}
          onClick={() => report(nativeAction('open_uninstall_settings'))}
        >
          <Trash2 size={16} />
          Open uninstall settings
        </button>
      </SettingRow>
    </>
  );
}
export default function SettingsPage({ privacy = false }: { privacy?: boolean }) {
  const state = useStore();
  const [section, setSection] = useState<Section>(privacy ? 'privacy' : 'general');
  const [draft, setDraft] = useState<Settings>(state.settings);
  const [dirty, setDirty] = useState(false);
  const [error, setError] = useState('');
  const [updateBusy, setUpdateBusy] = useState(false);
  const [update, setUpdate] = useState<{
    available: boolean;
    version?: string;
    body?: string;
    message: string;
  } | null>(null);
  const [version, setVersion] = useState<string | null>(null);
  const updatesConfigured =
    native && !!state.settings.updater_endpoint && !!state.settings.updater_pubkey;
  useEffect(() => {
    if (native)
      void getVersion()
        .then(setVersion)
        .catch(() => {});
  }, []);
  useEffect(() => {
    if (!dirty) setDraft(state.settings);
  }, [state.settings, dirty]);
  const change = <K extends keyof Settings>(key: K, value: Settings[K]) => {
    setDraft((old) => ({ ...old, [key]: value }));
    setDirty(true);
    setError('');
  };
  const save = async () => {
    try {
      if (!draft.hotkey.trim()) throw new Error('Enter a global shortcut.');
      if (
        !Number.isFinite(draft.max_items) ||
        draft.max_items < 1 ||
        !Number.isFinite(draft.max_item_mb) ||
        draft.max_item_mb < 1 ||
        draft.retention_days < 0
      )
        throw new Error(
          'History count and maximum item size must be positive; retention days cannot be negative.',
        );
      for (const pattern of draft.ignore_patterns) {
        try {
          new RegExp(pattern);
        } catch {
          throw new Error(`Invalid ignore pattern: ${pattern}`);
        }
      }
      await state.saveSettings(draft);
      setDirty(false);
      setError('');
    } catch (e) {
      setError(String(e).replace(/^Error:\s*/, ''));
    }
  };
  const toggle = (
    key:
      | 'auto_start'
      | 'start_minimized'
      | 'close_to_tray'
      | 'skip_sensitive'
      | 'link_metadata'
      | 'sequential_paste',
    label: string,
  ) => <Toggle label={label} checked={draft[key]} onChange={(value) => change(key, value)} />;
  const sections: { id: Section; title: string; Icon: typeof Monitor }[] = [
    { id: 'general', title: 'General', Icon: Settings2 },
    { id: 'hotkeys', title: 'Hotkeys', Icon: Keyboard },
    { id: 'appearance', title: 'Appearance', Icon: Palette },
    { id: 'capture', title: 'Capture rules', Icon: Clipboard },
    { id: 'privacy', title: 'Privacy', Icon: Shield },
    { id: 'storage', title: 'Storage & backups', Icon: Database },
    { id: 'about', title: 'About & updates', Icon: Info },
  ];
  return (
    <section className="settings-page">
      <header className="settings-header">
        <button className="text-button" onClick={() => state.setPage('library')}>
          <ArrowLeft size={17} />
          Back to library
        </button>
        <h1>{privacy ? 'Privacy & storage' : 'Settings'}</h1>
        <p>Make ClipFlow feel like part of your workflow.</p>
      </header>
      <div className="settings-body">
        <nav className="settings-nav" aria-label="Settings sections">
          {sections.map(({ id, title, Icon }) => (
            <button
              key={id}
              aria-current={section === id ? 'page' : undefined}
              className={section === id ? 'selected' : ''}
              onClick={() => setSection(id)}
            >
              <Icon size={17} />
              {title}
            </button>
          ))}
        </nav>
        <div className="settings-content">
          <h2>{sections.find((s) => s.id === section)?.title}</h2>
          {section === 'general' && (
            <>
              <SettingRow
                title="Launch at sign-in"
                description="Start ClipFlow when you sign in to your computer."
              >
                {toggle('auto_start', 'Launch at sign-in')}
              </SettingRow>
              <SettingRow
                title="Start in the tray"
                description="Keep the library hidden when ClipFlow starts."
              >
                {toggle('start_minimized', 'Start in the tray')}
              </SettingRow>
              <SettingRow
                title="Close to tray"
                description="Closing the library keeps clipboard capture running."
              >
                {toggle('close_to_tray', 'Close to tray')}
              </SettingRow>
              <SettingRow
                title="Sequential paste"
                description="Queue selected clips and paste them one by one in selection order."
              >
                {toggle('sequential_paste', 'Sequential paste')}
              </SettingRow>
              <SettingRow
                title="Clipboard capture"
                description="Pause capture without removing anything already saved."
              >
                <button className="button" onClick={() => report(state.setPaused(!state.paused))}>
                  {state.paused ? 'Resume capture' : 'Pause capture'}
                </button>
              </SettingRow>
            </>
          )}
          {section === 'hotkeys' && (
            <>
              <SettingRow
                title="Quick paste shortcut"
                description="Choose the popup shortcut. Alt+1–9 are reserved for direct paste. Conflicts are checked when you save."
              >
                <input
                  aria-label="Global quick paste shortcut"
                  className="shortcut-input"
                  value={draft.hotkey}
                  onChange={(e) => change('hotkey', e.target.value)}
                  placeholder="Alt+V"
                  onKeyDown={(event) => {
                    if (
                      event.key === 'Tab' ||
                      event.key === 'Backspace' ||
                      event.key === 'Delete' ||
                      ['Alt', 'Shift', 'Control', 'Meta'].includes(event.key)
                    )
                      return;
                    if (event.altKey || event.ctrlKey || event.metaKey) {
                      event.preventDefault();
                      change(
                        'hotkey',
                        [
                          event.ctrlKey && 'Ctrl',
                          event.altKey && 'Alt',
                          event.shiftKey && 'Shift',
                          event.metaKey && 'Super',
                          event.key.length === 1 ? event.key.toUpperCase() : event.key,
                        ]
                          .filter(Boolean)
                          .join('+'),
                      );
                    }
                  }}
                />
              </SettingRow>
              <div className="shortcut-table">
                {[
                  ['Ctrl + K', 'Focus search'],
                  ['↑ / ↓', 'Select a clip'],
                  ['Enter', 'Paste selected clip'],
                  ['Ctrl + Enter', 'Copy selected clip'],
                  ['Alt + 1…9', 'Paste a recent clip directly; popup uses its current results'],
                  ['P', 'Pin selected clip while the list is focused'],
                  ['Delete', 'Delete selected clips while the list is focused'],
                  ['Esc', 'Close dialog, clear search, or hide quick paste'],
                ].map(([key, label]) => (
                  <div key={key}>
                    <kbd>{key}</kbd>
                    <span>{label}</span>
                  </div>
                ))}
              </div>
            </>
          )}
          {section === 'appearance' && (
            <>
              <SettingRow
                title="Theme"
                description="Switch between Graphite + Mint, Warm Light, or your system preference."
              >
                <div className="theme-picker" role="group" aria-label="Theme">
                  {(
                    [
                      { id: 'light', title: 'Light', Icon: Sun },
                      { id: 'dark', title: 'Dark', Icon: Moon },
                      { id: 'system', title: 'System', Icon: Monitor },
                    ] as const
                  ).map(({ id, title, Icon }) => (
                    <button
                      key={id}
                      aria-pressed={draft.theme === id}
                      className={draft.theme === id ? 'selected' : ''}
                      onClick={() => change('theme', id)}
                    >
                      <Icon size={18} />
                      {title}
                    </button>
                  ))}
                </div>
              </SettingRow>
              <SettingRow title="List density" description="Choose how much space each clip uses.">
                <select
                  aria-label="List density"
                  value={draft.density}
                  onChange={(e) => change('density', e.target.value as 'comfortable' | 'compact')}
                >
                  <option value="comfortable">Comfortable</option>
                  <option value="compact">Compact</option>
                </select>
              </SettingRow>
              <SettingRow
                title="Font size"
                description="Adjust the reading size throughout the library."
              >
                <select
                  aria-label="Font size"
                  value={draft.font_size}
                  onChange={(e) => change('font_size', Number(e.target.value))}
                >
                  {[12, 13, 14, 15, 16, 18].map((value) => (
                    <option value={value} key={value}>
                      {value} px
                    </option>
                  ))}
                </select>
              </SettingRow>
            </>
          )}
          {section === 'capture' && (
            <>
              <SettingRow
                title="Maximum item size"
                description="Skip individual clips larger than this limit."
              >
                <label className="unit-input">
                  <input
                    aria-label="Maximum item size in megabytes"
                    type="number"
                    min={1}
                    max={1024}
                    value={draft.max_item_mb}
                    onChange={(e) => change('max_item_mb', Number(e.target.value))}
                  />
                  <span>MB</span>
                </label>
              </SettingRow>
              <SettingRow
                title="Skip sensitive content"
                description="Avoid capturing content that looks like a password or credit-card number."
              >
                {toggle('skip_sensitive', 'Skip sensitive content')}
              </SettingRow>
              <div className="setting-textarea">
                <label>
                  Ignored apps
                  <textarea
                    aria-label="Ignored apps"
                    rows={5}
                    value={draft.ignored_apps.join('\n')}
                    onChange={(e) => change('ignored_apps', e.target.value.split('\n'))}
                    onBlur={() =>
                      change(
                        'ignored_apps',
                        draft.ignored_apps.map((v) => v.trim()).filter(Boolean),
                      )
                    }
                  />
                </label>
                <p>One app executable per line. Password managers are excluded by default.</p>
              </div>
              <div className="setting-textarea">
                <label>
                  Ignore patterns
                  <textarea
                    aria-label="Ignore patterns"
                    rows={4}
                    spellCheck={false}
                    value={draft.ignore_patterns.join('\n')}
                    onChange={(e) => change('ignore_patterns', e.target.value.split('\n'))}
                    onBlur={() =>
                      change(
                        'ignore_patterns',
                        draft.ignore_patterns.map((v) => v.trim()).filter(Boolean),
                      )
                    }
                    placeholder={'One regular expression per line\n^SECRET_'}
                  />
                </label>
                <p>Matching clipboard text is skipped. Invalid expressions cannot be saved.</p>
              </div>
              <SettingRow
                title="Fetch link titles"
                description="Optional network access: visit copied links to fetch page titles. Off by default."
              >
                {toggle('link_metadata', 'Fetch link titles')}
              </SettingRow>
            </>
          )}
          {section === 'privacy' && (
            <>
              <div className="privacy-callout">
                <Shield size={24} />
                <div>
                  <h3>Your clipboard stays on this device.</h3>
                  <p>
                    ClipFlow has no telemetry. Capture and search run locally. Link metadata and
                    update checks only use the network when enabled or requested.
                  </p>
                </div>
              </div>
              <SettingRow
                title={`Database encryption${state.encryption ? (state.encryption.enabled ? ' · On' : ' · Off') : ''}`}
                description={
                  state.encryption
                    ? state.encryption.scope +
                      (state.encryption.available
                        ? ''
                        : ' This build does not include database encryption.')
                    : 'Encryption status is available in the desktop app. A supported encrypted database and an OS keychain are required.'
                }
              >
                <button
                  className="button"
                  disabled={!state.encryption?.available || state.busy}
                  onClick={() =>
                    report(
                      nativeAction('set_encryption', { enabled: !state.encryption?.enabled }).then(
                        () => state.refresh(),
                      ),
                    )
                  }
                >
                  <Lock size={16} />
                  {state.encryption?.enabled ? 'Disable encryption' : 'Enable encryption'}
                </button>
              </SettingRow>
              <p className="settings-note">
                Encryption covers the active database. Image files, exported JSON/ZIP backups, and
                preserved migration or import sources remain unencrypted.
              </p>
              <SettingRow
                title="Sensitive content"
                description="Configure ignored apps, content patterns, and sensitive-content detection."
              >
                <button className="button" onClick={() => setSection('capture')}>
                  Capture rules
                </button>
              </SettingRow>
              <SettingRow
                title="History & backups"
                description="Review storage use, remove old history, or export your data."
              >
                <button className="button" onClick={() => setSection('storage')}>
                  Manage storage
                </button>
              </SettingRow>
            </>
          )}
          {section === 'storage' && (
            <>
              <SettingRow
                title="History limit"
                description="Pinned clips and snippets are protected from automatic retention."
              >
                <label className="unit-input">
                  <input
                    aria-label="Maximum history items"
                    type="number"
                    min={1}
                    value={draft.max_items}
                    onChange={(e) => change('max_items', Number(e.target.value))}
                  />
                  <span>clips</span>
                </label>
              </SettingRow>
              <SettingRow
                title="Remove clips older than"
                description="Set to 0 to keep history without an age limit."
              >
                <label className="unit-input">
                  <input
                    aria-label="Retention in days"
                    type="number"
                    min={0}
                    value={draft.retention_days}
                    onChange={(e) => change('retention_days', Number(e.target.value))}
                  />
                  <span>days</span>
                </label>
              </SettingRow>
              <StoragePanel />
            </>
          )}
          {section === 'about' && (
            <>
              <div className="about-card">
                <img className="about-mark" src={brandIcon} width={56} height={56} alt="" />
                <h3>ClipFlow</h3>
                <p>{version ? `Version ${version}` : 'Version unavailable'}</p>
                <span>Stored on this device. Always within reach.</span>
              </div>
              <SettingRow
                title="Software updates"
                description="Check only when requested. An update server and signing public key are required. Save a new endpoint before checking."
              >
                <button
                  className="button"
                  disabled={updateBusy || !updatesConfigured || dirty}
                  onClick={() => {
                    setUpdateBusy(true);
                    report(
                      command<{
                        available: boolean;
                        version?: string;
                        body?: string;
                        message: string;
                      }>('check_update')
                        .then((result) => {
                          setUpdate(result);
                          state.notify(result.message);
                        })
                        .finally(() => setUpdateBusy(false)),
                    );
                  }}
                >
                  <RefreshCw size={16} />
                  {updateBusy
                    ? 'Checking…'
                    : updatesConfigured
                      ? 'Check for updates'
                      : 'Updates not configured'}
                </button>
              </SettingRow>
              {update && (
                <div className="update-result" role="status">
                  <h3>
                    {update.available
                      ? `Version ${update.version || ''} is available`
                      : 'You’re up to date'}
                  </h3>
                  {update.body && <p>{update.body}</p>}
                  {update.available && (
                    <button
                      className="button primary"
                      disabled={updateBusy}
                      onClick={() => {
                        setUpdateBusy(true);
                        report(nativeAction('install_update').finally(() => setUpdateBusy(false)));
                      }}
                    >
                      <Download size={16} />
                      {updateBusy ? 'Installing…' : 'Install update & restart'}
                    </button>
                  )}
                </div>
              )}
              <label className="full-label">
                Update endpoint
                <input
                  type="url"
                  value={draft.updater_endpoint}
                  onChange={(e) => change('updater_endpoint', e.target.value)}
                  placeholder="https://your-update-server/…"
                />
              </label>
              <label className="full-label">
                Signing public key
                <textarea
                  aria-label="Signing public key"
                  rows={3}
                  spellCheck={false}
                  value={draft.updater_pubkey}
                  onChange={(e) => change('updater_pubkey', e.target.value)}
                  placeholder="Public key supplied by the app distributor"
                />
              </label>
              <p className="settings-note">
                Only use an update endpoint and signing key you trust. Updates are never installed
                automatically.
              </p>
            </>
          )}
        </div>
      </div>
      <footer className="settings-save">
        <div>
          {error ? (
            <span className="form-error" role="alert">
              {error}
            </span>
          ) : dirty ? (
            <span>Unsaved changes</span>
          ) : (
            <span className="saved-status">
              <Check size={15} />
              Settings are up to date
            </span>
          )}
        </div>
        <button
          className="button"
          disabled={!dirty || state.busy}
          onClick={() => {
            setDraft(state.settings);
            setDirty(false);
            setError('');
          }}
        >
          Discard
        </button>
        <button
          className="button primary"
          disabled={!dirty || state.busy}
          onClick={() => void save()}
        >
          {state.busy ? 'Saving…' : 'Save changes'}
        </button>
      </footer>
    </section>
  );
}
