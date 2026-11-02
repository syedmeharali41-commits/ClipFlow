// ─── React hook: useSettings ─────────────────────────────────────────────────
import { useState, useCallback, useEffect } from 'react';
import type { AppSettings, AppStats } from '../types/clipboard';

const DEFAULT_SETTINGS: AppSettings = {
  autoStart: true,
  maxItems: 10000,
  autoDeleteDays: 0,
  language: 'en',
};

const DEFAULT_STATS: AppStats = {
  totalItems: 0,
  lastCopied: null,
  storageUsage: 0,
};

export function useSettings() {
  const [settings, setSettings]   = useState<AppSettings>(DEFAULT_SETTINGS);
  const [stats, setStats]         = useState<AppStats>(DEFAULT_STATS);
  const [saveError, setSaveError] = useState<string | null>(null);

  // Load settings once on mount
  useEffect(() => {
    if (!window.electronAPI) return;
    window.electronAPI.getSettings()
      .then(s => { if (s) setSettings(s); })
      .catch(() => {}); // keep defaults on failure
  }, []);

  // Refresh stats on demand (called when settings panel opens)
  const refreshStats = useCallback(async () => {
    if (!window.electronAPI) return;
    try {
      const st = await window.electronAPI.getStats();
      if (st) setStats(st);
    } catch (_) {}
  }, []);

  const updateSetting = useCallback(async (
    key: keyof AppSettings,
    value: AppSettings[keyof AppSettings]
  ) => {
    const prev        = settings;
    const newSettings = { ...settings, [key]: value };
    setSettings(newSettings); // optimistic update
    setSaveError(null);

    if (!window.electronAPI) return;
    try {
      const result = await window.electronAPI.saveSettings(newSettings);
      if (result && result.success === false) {
        setSettings(prev);
        setSaveError(result.error ?? 'Failed to save settings');
      }
    } catch (e: unknown) {
      setSettings(prev);
      setSaveError(e instanceof Error ? e.message : 'Failed to save settings');
    }
  }, [settings]);

  const clearSaveError = useCallback(() => setSaveError(null), []);

  return { settings, stats, saveError, refreshStats, updateSetting, clearSaveError };
}
