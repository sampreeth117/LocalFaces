# LocalFaces

A completely local Windows desktop photo organizer built with **Rust** and **Tauri v2** that finds, embeds, and groups faces across your folders — similar to Google Photos' *People* view, with zero cloud uploads.

## Key Features (V1)

- **100% Local & Read-Only:** Original photos are never modified, moved, renamed, or deleted. All index data, face embeddings, thumbnails, and downloaded models live under `%LOCALAPPDATA%\LocalFaces\`.
- **Two Scan Modes:**
  - Pick specific folders or drives manually.
  - One-click **Scan All Drives** with smart system/cache exclusions (`Windows`, `Program Files`, `AppData`, `$Recycle.Bin`, `node_modules`, `.git`, etc.) previewed before starting.
- **Pluggable Open-License Face Models** *(one-time download, SHA-256 verified, offline afterwards)*:
  - **Standard Open (default):** OpenCV Zoo **YuNet** (MIT) + **SFace** (Apache 2.0, 128-D)
  - **Enhanced Open:** OpenCV Zoo **YuNet** (MIT) + **AuraFace-v1** `glintr100.onnx` (Apache 2.0, 512-D)
- **Built for Large Libraries (~20k+ photos):** Incremental re-scans skip unchanged files, background scanning supports Pause / Resume / Cancel, virtualized scrolling keeps the UI snappy, and cached disk thumbnails handle **JPG, PNG, WebP, BMP, GIF, TIFF, and HEIC**.
- **People Management:** Rename people, merge duplicate clusters, detach wrongly matched faces (with exclusion memory so re-clustering respects your fix), and inspect bounding boxes in a keyboard-friendly lightbox.
- **Directory Details:** Folder tree showing full path, recursive/direct photo counts, total size, date range, faces found, clickable people pills per folder, and subfolder breakdown.
- **Switchable Light / Dark / System Theme** and **Current User / All Users Windows Installer** (`-setup.exe`).

## Download (Windows)

Grab the latest Windows installer (`LocalFaces_<version>_x64-setup.exe`) from [**GitHub Releases**](https://github.com/sampreeth117/LocalFaces/releases).
The installer lets you choose **Current User** or **All Users** during setup. *(Note: unsigned open-source installers trigger a standard Windows SmartScreen prompt — click **More info → Run anyway**.)*

## Privacy & Licensing

- **Code License:** Apache License 2.0 — see [LICENSE](./LICENSE).
- **Model Weights & Patents:** No `.onnx` weights are committed to this repository or bundled in the installer. See [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) for model sources, licenses, and the HEVC/HEIC patent note.

## Building From Source (Windows)

### Prerequisites
- Windows 10/11 (with WebView2 Runtime — preinstalled on Windows 11)
- [Rust (`rustup`)](https://rustup.rs/) with MSVC toolchain
- Visual Studio 2022 Build Tools (**Desktop development with C++** workload)
- [Node.js](https://nodejs.org/) (LTS)

```powershell
git clone https://github.com/sampreeth117/LocalFaces.git
cd LocalFaces
```

### Development
```powershell
npm install
npm run tauri dev
```

### Tests & Type Check
```powershell
npm run typecheck
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

### Build Windows Installer (`.exe` — Current User or All Users)
```powershell
npm run build:installer
```
The NSIS installer is written to `src-tauri/target/release/bundle/nsis/`.

## Optional GPU Acceleration

LocalFaces runs on CPU out of the box using ONNX Runtime. On Windows 10/11 with a DirectX 12 GPU, you can switch compute backend between **CPU** and **DirectML** in **Settings** (when built with the `directml` Cargo feature, enabled by default in this repo).

## Contributing / Roadmap

Planned future upgrades include drag-and-drop face assignment, duplicate photo detection, date/timeline view, smart albums, and portable database export.
