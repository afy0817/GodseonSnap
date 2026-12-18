# Godseon Snap

[한국어](README.md)

Fast cross-platform screen capture, annotation editor, offline OCR (Korean & English), multi-QR code decoder, and screen recorder for macOS, Windows, and Linux (Ubuntu).

## Features

- **Still Capture**: Frozen-screen region capture (instant capture on drag release, pixel loupe with 4×–16× zoom, 1px arrow cursor nudge, `Shift` square lock, `C`/`Shift+C` pixel color copy), window capture (auto boundary detection & optional window shadow), current monitor or stitched multi-monitor capture, delayed timer (3s / 5s / 10s), recapture last region, open image from clipboard, and configurable post-capture actions (copy to clipboard, auto-save to file, open editor window).
- **Ribbon Toolbar Editor**: Arrow, line, rectangle, ellipse, freehand pen, highlighter (with live brush size guide), text (CJK fonts, outline, background), auto-incrementing step counters (`1, 2, 3`), pixelation mosaic, Gaussian blur, select/move/resize/delete, Undo/Redo, crop, resize, 90° rotation, and canvas expansion.
- **Utilities & Offline Recognition**: Always-on-top pinned windows (drag to move, scroll to resize, `Shift+scroll` opacity, right-click menu), eyedropper color picker (HEX/RGB one-click copy), dedicated editor inspection panel with **bundled offline ONNX OCR** (Korean & English, full-image or dragged region extraction) and **multi / logo / dot / colored QR code decoder** (auto-detection after capture, `#1`/`#2` canvas markers, copy/open per match, copy all).
- **Screen Recording**: Region, fullscreen, and single-window recording; **MP4 (H.264 and H.265/HEVC with automatic hardware encoder probe & `hvc1` tag), 2-pass palette-optimized GIF, and WebM** output; silent / system audio / microphone / mixed recording; outside-only recording border; blinking red tray/menu-bar icon while recording (solid orange when paused, click icon to stop, recording shortcut toggles pause); instant save with bottom-right completion toast (Open Folder / Copy Path).
- **System Integration**: Tray/menu-bar resident mode (macOS `Cmd+Q` hides to background), customizable global shortcuts, URL scheme (`godseonsnap://`), native OS outbound drag-and-drop, PNG / JPEG / WebP export with filename templates (`{date}`, `{time}`, `{ms}`, `{app}`, `{seq}`), Korean/English UI, launch at login, and GitHub update checks.

## URL Scheme

Trigger capture and recording actions from Raycast, Alfred, Shortcuts, or scripts using `godseonsnap://` URLs.

| URL | Action |
|---|---|
| `godseonsnap://open`, `godseonsnap://settings` | Focus main window or open Settings |
| `godseonsnap://capture/region` | Region capture |
| `godseonsnap://capture/window` | Window capture |
| `godseonsnap://capture/fullscreen` (`?scope=all`) | Current monitor (or all monitors) capture |
| `godseonsnap://capture/last-region` | Recapture last region |
| `godseonsnap://capture/delay?seconds=3&target=region` | Delayed capture (`seconds=3\|5\|10`, `target=region\|window\|current\|all`) |
| `godseonsnap://clipboard` | Open clipboard image |
| `godseonsnap://record/region`, `fullscreen`, `window` | Start region / fullscreen / window recording |
| `godseonsnap://record/pause`, `stop` | Pause/resume or stop and save recording |

## Downloads & Prerequisites

Download from [Releases](../../releases).

- **macOS (Apple Silicon)**: `GodseonSnap-<version>-macos-arm64.dmg` (signed with a persistent self-signed certificate, not notarized). Grant Screen Recording permission under System Settings → Privacy & Security.
- **Windows 10 / 11 (x64)**: Distributed via **[Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) (MSIX)** (certified and signed by Microsoft, Store-managed updates, `godseonsnap://` protocol, `StartupTask` launch at login).
- **Linux (Ubuntu 24.04)**: `.deb` and `.AppImage`. Full features on X11; Wayland uses `xdg-desktop-portal` fallback (Wayland's security model restricts app-level global shortcuts, arbitrary window coordinates, and always-on-top pinning).
- **FFmpeg (only needed for screen recording)**: Godseon Snap does not bundle FFmpeg. Still capture, editing, OCR, and QR decoding work without FFmpeg; install FFmpeg via Homebrew (`brew install ffmpeg`), WinGet (`winget install --id Gyan.FFmpeg -e`), or APT (`sudo apt install ffmpeg`) for recording. macOS system audio recording requires a virtual loopback input device such as BlackHole 2ch.

## Development

```bash
bash scripts/fetch-ocr-models.sh   # Fetch bundled OCR models if missing
pnpm install
pnpm run test:ts
pnpm run test:rust
pnpm run build
pnpm run tauri dev
```

## Windows distribution (Microsoft Store · MSIX)

- Every stable `v*` tag builds `GodseonSnap.exe` linked against official MIT Microsoft ONNX Runtime 1.32.0, packs it with bundled OCR models and `packaging/windows/AppxManifest.xml` into `.msix`, archives the `msix-windows` workflow artifact, and automatically submits the package to the [Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) (Product ID `9MT461H9HCDL`) via `msstore-cli`.
- When running as a packaged MSIX app (`GetCurrentPackageFullName`), the in-app GitHub update check is hidden and launch-at-login uses Windows `StartupTask`. See [Privacy policy](PRIVACY.md).

## License

[MIT](LICENSE). Bundled PaddleOCR/RapidOCR ONNX models, official Microsoft ONNX Runtime (`MIT`), and Rust/npm dependencies (`rapidocr-core`, `xcap`, `cpal`, `ort`, `rxing`, `rqrr`, Tauri, React) are licensed under MIT / Apache-2.0 compatible licenses.
