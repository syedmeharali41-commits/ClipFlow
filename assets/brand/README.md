# ClipFlow identity

`clipflow-icon.png` is the original 1254 × 1254 transparent raster master: a mint flow monogram on a graphite rounded tile. The artwork was created with AI assistance for ClipFlow.

Regenerate the platform icon family, browser favicon and frontend mark from the repository root:

```powershell
npm run icons
```

The script uses Tauri's icon generator and copies its 128 px and 32 px outputs into the frontend. Windows ICO contains multiple sizes for Explorer, taskbar, tray and setup. Installer and uninstaller use the same identity. The quick-paste header keeps its compact text-only layout.

This is a raster source, not a vector logo. Keep the master intact when regenerating assets.
