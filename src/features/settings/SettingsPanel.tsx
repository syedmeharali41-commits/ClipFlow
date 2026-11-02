import React, { useState, useEffect } from 'react';
import { Database, Activity, Clock, Save, Download, Upload, Share2 } from 'lucide-react';
import { safeFormat } from '../../utils/formatDate';
import { Toast } from '../../components/Toast';
import type { AppSettings, AppStats, ClipboardItem } from '../../types/clipboard';

interface SettingsPanelProps {
  settings: AppSettings;
  stats: AppStats;
  onUpdateSetting: (key: keyof AppSettings, value: AppSettings[keyof AppSettings]) => void;
  onImportItems: (items: ClipboardItem[]) => void;
  saveError: string | null;
  onClearSaveError: () => void;
  refreshStats?: () => void;
}

function formatBytes(bytes: number) {
  if (bytes === 0) return '0 B';
  const k = 1024, sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

export const SettingsPanel: React.FC<SettingsPanelProps> = ({
  settings, stats, onUpdateSetting, onImportItems, saveError, onClearSaveError, refreshStats,
}) => {
  const [confirmClear, setConfirmClear]             = useState(false);
  const [confirmClearPinned, setConfirmClearPinned] = useState(false);
  const [toast, setToast] = useState<{ msg: string; type: 'success' | 'error' } | null>(null);


  useEffect(() => {
    if (saveError) {
      setToast({ msg: saveError, type: 'error' });
      onClearSaveError();
    }
  }, [saveError, onClearSaveError]);

  const showToast = (msg: string, type: 'success' | 'error' = 'success') =>
    setToast({ msg, type });

  const handleExportBackup = async () => {
    if (!window.electronAPI) return;
    const res = await window.electronAPI.exportBackup();
    if (res.message) showToast(res.message, res.success ? 'success' : 'error');
  };

  const handleImportBackup = async () => {
    if (!window.electronAPI) return;
    const res = await window.electronAPI.importBackup();
    if (res.success && res.items) {
      onImportItems(res.items);
      if (res.message) showToast(res.message, 'success');
    } else if (res.message) {
      showToast(res.message, 'error');
    }
    // Refresh items to ensure UI is in sync
    const refreshed = await window.electronAPI.getClipboardHistory();
    onImportItems(refreshed || []);
  };

  const handleExportShare = async () => {
    if (!window.electronAPI) return;
    const res = await window.electronAPI.exportShare();
    if (res.message) showToast(res.message, res.success ? 'success' : 'error');
  };

  const handleClearUnpinned = async () => {
    if (!window.electronAPI) return;
    const updated = await window.electronAPI.clearUnpinnedHistory();
    onImportItems(updated || []);
    setConfirmClear(false);
    showToast('Unpinned history cleared.');
    // Refresh items immediately
    const refreshed = await window.electronAPI.getClipboardHistory();
    onImportItems(refreshed || []);
    refreshStats?.();
  };

  const handleClearPinned = async () => {
    if (!window.electronAPI) return;
    const updated = await window.electronAPI.clearPinnedHistory();
    onImportItems(updated || []);
    setConfirmClearPinned(false);
    showToast('Pinned items cleared.');
    // Refresh items immediately
    const refreshed = await window.electronAPI.getClipboardHistory();
    onImportItems(refreshed || []);
    refreshStats?.();
  };

  return (
    <div className="settings-panel">
      {toast && <Toast message={toast.msg} type={toast.type} onDone={() => setToast(null)} />}

      {/* ── 1. Preferences ──────────────────────────────────────────────────── */}
      <h2 className="settings-title">Preferences</h2>
      <div className="setting-group">
        <label className="setting-item">
          <div className="setting-info">
            <strong>Auto-start with Windows</strong>
            <span>Run in background tracking clipboard</span>
          </div>
          <input type="checkbox" checked={settings.autoStart}
            onChange={e => onUpdateSetting('autoStart', e.target.checked)} />
        </label>

        <label className="setting-item">
          <div className="setting-info">
            <strong>Max History Limit</strong>
            <span>Maximum items before old unpinned items are deleted</span>
          </div>
          <select value={settings.maxItems}
            onChange={e => onUpdateSetting('maxItems', parseInt(e.target.value))}>
            <option value={0}>No limit</option>
            <option value={100}>100 items</option>
            <option value={500}>500 items</option>
            <option value={1000}>1,000 items</option>
            <option value={10000}>10,000 items</option>
          </select>
        </label>

        <label className="setting-item">
          <div className="setting-info">
            <strong>Auto-delete old history</strong>
            <span>Remove unpinned items older than</span>
          </div>
          <select value={settings.autoDeleteDays}
            onChange={e => onUpdateSetting('autoDeleteDays', parseInt(e.target.value))}>
            <option value={0}>Never (Disabled)</option>
            <option value={1}>1 Day</option>
            <option value={7}>7 Days</option>
            <option value={30}>30 Days</option>
          </select>
        </label>
      </div>



      {/* ── 3. Danger Zone ──────────────────────────────────────────────────── */}
      <h2 className="settings-title" style={{ marginTop: 24, color: '#f87171' }}>⚠️ Danger Zone</h2>
      <div className="setting-group">
        <div className="setting-item" style={{ flexDirection: 'column', alignItems: 'flex-start', gap: 10 }}>
          <div className="setting-info">
            <strong>Clear Unpinned History</strong>
            <span>Delete all items except pinned ones.</span>
          </div>
          {!confirmClear ? (
            <button className="danger-btn" onClick={() => setConfirmClear(true)}>🗑️ Clear Unpinned Items</button>
          ) : (
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <span style={{ fontSize: 12, color: '#f87171' }}>Are you sure?</span>
              <button className="danger-btn" onClick={handleClearUnpinned}>Yes, Delete All</button>
              <button onClick={() => setConfirmClear(false)}
                style={{ background: 'rgba(255,255,255,0.06)', border: '1px solid rgba(255,255,255,0.12)', color: '#d4d4d4', padding: '8px 14px', borderRadius: 6, fontSize: 13, cursor: 'pointer' }}>
                Cancel
              </button>
            </div>
          )}
        </div>

        <div className="setting-item" style={{ flexDirection: 'column', alignItems: 'flex-start', gap: 10 }}>
          <div className="setting-info">
            <strong>Clear Pinned Items</strong>
            <span>Delete all pinned items. Unpinned history will not be affected.</span>
          </div>
          {!confirmClearPinned ? (
            <button className="danger-btn" onClick={() => setConfirmClearPinned(true)}>📌 Clear Pinned Items</button>
          ) : (
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <span style={{ fontSize: 12, color: '#f87171' }}>Are you sure?</span>
              <button className="danger-btn" onClick={handleClearPinned}>Yes, Delete Pinned</button>
              <button onClick={() => setConfirmClearPinned(false)}
                style={{ background: 'rgba(255,255,255,0.06)', border: '1px solid rgba(255,255,255,0.12)', color: '#d4d4d4', padding: '8px 14px', borderRadius: 6, fontSize: 13, cursor: 'pointer' }}>
                Cancel
              </button>
            </div>
          )}
        </div>
      </div>

      {/* ── 3. Data Management / Backup ─────────────────────────────────────── */}
      <h2 className="settings-title" style={{ marginTop: 24 }}>
        <Database size={14} style={{ display: 'inline', marginRight: 4 }} />
        Data Management / Backup
      </h2>
      <div className="setting-group" style={{ padding: '12px', display: 'flex', gap: '8px' }}>
        {([
          { label: 'Restore', Icon: Download, color: '#3b82f6', action: handleImportBackup },
          { label: 'Backup',  Icon: Upload,   color: '#10b981', action: handleExportBackup },
          { label: 'Share',   Icon: Share2,   color: '#f59e0b', action: handleExportShare  },
        ] as const).map(({ label, Icon, color, action }) => (
          <button key={label} onClick={action}
            style={{ flex: 1, padding: '8px', display: 'flex', flexDirection: 'column',
              alignItems: 'center', gap: '4px', background: '#2d2d30',
              border: '1px solid #3a3a3a', borderRadius: '6px', color: '#d4d4d4', cursor: 'pointer' }}>
            <Icon size={16} color={color} />
            <span style={{ fontSize: '11px', fontWeight: 500 }}>{label}</span>
          </button>
        ))}
      </div>

      {/* ── 4. Statistics & Info ─────────────────────────────────────────────── */}
      <h2 className="settings-title" style={{ marginTop: 24 }}>
        <Activity size={14} style={{ display: 'inline', marginRight: 4 }} />
        Statistics &amp; Info
      </h2>
      <div className="stats-grid">
        <div className="stat-card">
          <Database size={16} />
          <div className="stat-val">{stats.totalItems.toLocaleString()}</div>
          <div className="stat-lbl">Total Items</div>
        </div>
        <div className="stat-card">
          <Save size={16} />
          <div className="stat-val">{formatBytes(stats.storageUsage)}</div>
          <div className="stat-lbl">Space Used</div>
        </div>
        <div className="stat-card">
          <Clock size={16} />
          <div className="stat-val" style={{ fontSize: '11px' }}>
            {safeFormat(stats.lastCopied, 'MMM d, h:mm a', 'Never')}
          </div>
          <div className="stat-lbl">Last Copied</div>
        </div>
      </div>
    </div>
  );
};
