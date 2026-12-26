# Publishing LocalFaces to GitHub

A practical checklist for publishing **LocalFaces** as a clean, license-compliant public GitHub repository.

## 1. Before You Push — Safety Check
Double-check that none of these are staged in git (`.gitignore` already excludes them):
- Model weight files (`*.onnx`, `models/`)
- Personal photos or test folders (`sample-photos/`)
- Local databases or cached images (`*.db`, `*.sqlite*`, `thumbnails/`, `avatars/`, `local-data/`)
- Build artifacts (`node_modules/`, `dist/`, `src-tauri/target/`)

Run `git status` before every commit to confirm.

## 2. Create the Public Repository on GitHub
1. Sign in to GitHub and click **New repository**.
2. **Repository name:** `LocalFaces`
3. **Description:** `Completely local Windows desktop photo organizer that detects and groups faces offline (Rust + Tauri v2).`
4. **Visibility:** **Public**
5. **Do NOT check** *Add a README*, *.gitignore*, or *Choose a license* — those files are already prepared locally in this project (`README.md`, `.gitignore`, `LICENSE` = Apache 2.0, `THIRD_PARTY_NOTICES.md`).
6. Click **Create repository** and copy the HTTPS URL (e.g., `https://github.com/<your-username>/LocalFaces.git`).

## 3. Understand Your Licensing Setup
- **Your source code (`LICENSE`):** **Apache License 2.0** — permissive, open-source and commercial friendly, includes an explicit patent grant, and aligns cleanly with SFace and AuraFace-v1.
- **Model weights:** Never committed to GitHub or bundled in the installer. The app downloads them once from official upstream repos and verifies SHA-256 checksums:
  - **YuNet** (OpenCV Zoo) — MIT
  - **SFace** (OpenCV Zoo) — Apache 2.0
  - **AuraFace-v1 `glintr100.onnx`** (fal) — Apache 2.0
- **Third-party notices (`THIRD_PARTY_NOTICES.md`):** Credits open-source libraries, model licenses, and includes the H.265/HEVC patent note for the pure-Rust HEIC decoder.

## 4. Initialize Git & Push to GitHub
Repository URL: `https://github.com/sampreeth117/LocalFaces.git`

```powershell
git init -b main
git status
git add .
git commit -m "feat: initial LocalFaces v0.1.0"
git remote add origin https://github.com/sampreeth117/LocalFaces.git
git push -u origin main
```

## 5. Build & Publish a Windows Installer Release
This repository includes `.github/workflows/ci.yml`:
- Every push / pull request to `main` automatically runs typecheck, frontend build, and `cargo test`.
- Whenever you push a version tag starting with `v`, GitHub Actions builds the Windows NSIS `-setup.exe` (supporting **Current User** and **All Users**) and attaches it to a **GitHub Release** automatically:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## 6. Recommended GitHub Repo Settings
- **Topics (About ⚙):** `rust`, `tauri`, `windows`, `face-recognition`, `photos`, `offline`, `onnx`, `privacy`, `local-first`
- **Branch protection (`Settings → Branches`):** Protect `main` so CI checks pass before merging PRs.
- **Code signing (optional later):** Unsigned Windows installers show a SmartScreen warning ("More info → Run anyway"). That's normal for open-source side projects; add EV/OV or Azure Trusted Signing later if you distribute widely.
- **README screenshots:** Once you run the app on a safe sample folder (or public-domain photos), add screenshots under `docs/images/` and link them in `README.md`.
