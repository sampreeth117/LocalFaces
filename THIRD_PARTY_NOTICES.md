# Third-Party Notices & Model Licenses

LocalFaces source code is licensed under the **Apache License 2.0** (see [LICENSE](./LICENSE)).
No pretrained ML model weight files (`.onnx`) are committed to this repository or bundled in the Windows installer.

## Optional Downloadable Model Packs

When a user triggers a one-time download inside **Settings → Models** (or during first-run setup), LocalFaces fetches the selected pack directly from its official upstream source and verifies integrity via SHA-256 into `%LOCALAPPDATA%\LocalFaces\models\`.

| Model | Role | Source | License |
| :--- | :--- | :--- | :--- |
| **YuNet** (`face_detection_yunet_2023mar.onnx`) | Face detection & 5-point landmarks | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) | **MIT License** |
| **SFace** (`face_recognition_sface_2021dec.onnx`) | 128-D face recognition embeddings (Standard Open pack) | [OpenCV Zoo](https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface) | **Apache License 2.0** |
| **AuraFace-v1** (`glintr100.onnx`) | 512-D face recognition embeddings (Enhanced Open pack) | [fal/AuraFace-v1 on Hugging Face](https://huggingface.co/fal/AuraFace-v1) | **Apache License 2.0** |

> Note: LocalFaces intentionally does **not** download or bundle the `scrfd_10g_bnkps.onnx` file packaged alongside `fal/AuraFace-v1` (or any InsightFace `buffalo_*` weights), because those pretrained weights carry non-commercial research restrictions.

## Key Runtime Libraries

- **Tauri v2** — MIT / Apache-2.0
- **ONNX Runtime (`ort`)** — MIT License (Microsoft ONNX Runtime / pykeio `ort`)
- **DirectML (`DirectML.dll`)** — Microsoft redistributable runtime bundled via `ort-sys` for optional Windows DirectX 12 GPU acceleration
- **SQLite (`rusqlite` bundled)** — Public Domain
- **React / TypeScript / Lucide Icons / TanStack Virtual** — MIT / ISC Licenses
- **`heif-oxide`** — MIT OR Apache-2.0 (pure-Rust HEIF/HEIC still-image decoder)

## HEIC / HEVC Patent Notice

The pure-Rust HEIC decoder code (`heif-oxide`) is licensed under MIT / Apache-2.0. However, the **H.265 / HEVC** compression standard itself may be subject to third-party patent pool licenses in certain jurisdictions if compiled binaries are distributed commercially. Users and downstream distributors are responsible for ensuring compliance in their own jurisdiction.
