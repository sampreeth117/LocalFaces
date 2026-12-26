import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  CacheStats,
  FolderDetail,
  FolderSummary,
  LibraryStats,
  ModelPackStatus,
  PersonDetail,
  PersonSummary,
  PhotoDetail,
  PhotoSummary,
  RootEntry,
  ScanErrorEntry,
  ScanProgress,
  SystemDrive,
} from "./types";

// On Windows WebView2, Tauri custom URI schemes are served via http://<scheme>.localhost/
const MEDIA_BASE = "http://localfaces.localhost";

export const thumbUrl = (photoId: number) => `${MEDIA_BASE}/thumb/${photoId}`;
export const avatarUrl = (faceId: number) => `${MEDIA_BASE}/avatar/${faceId}`;
export const photoUrl = (photoId: number) => `${MEDIA_BASE}/photo/${photoId}`;

export const api = {
  getSystemDrives: () => invoke<SystemDrive[]>("get_system_drives"),
  getRoots: () => invoke<RootEntry[]>("get_roots"),
  addRoot: (path: string, isDrive: boolean) =>
    invoke<RootEntry>("add_root", { path, isDrive }),
  removeRoot: (rootId: number) => invoke<void>("remove_root", { rootId }),

  startScan: (rootIds?: number[]) =>
    invoke<void>("start_scan", { rootIds: rootIds ?? null }),
  startScanAllDrives: (drivePaths: string[]) =>
    invoke<void>("start_scan_all_drives", { drivePaths }),
  pauseScan: () => invoke<void>("pause_scan"),
  resumeScan: () => invoke<void>("resume_scan"),
  cancelScan: () => invoke<void>("cancel_scan"),
  getScanStatus: () => invoke<ScanProgress>("get_scan_status"),

  getLibraryStats: () => invoke<LibraryStats>("get_library_stats"),

  listPeople: () => invoke<PersonSummary[]>("list_people"),
  getPersonDetail: (personId: number) =>
    invoke<PersonDetail>("get_person_detail", { personId }),
  renamePerson: (personId: number, name: string) =>
    invoke<void>("rename_person", { personId, name }),
  mergePeople: (targetId: number, sourceIds: number[]) =>
    invoke<void>("merge_people", { targetId, sourceIds }),
  detachFace: (faceId: number) => invoke<void>("detach_face", { faceId }),
  assignFaceToPerson: (faceId: number, personId: number) =>
    invoke<void>("assign_face_to_person", { faceId, personId }),
  reclusterFaces: () => invoke<void>("recluster_faces"),

  listFolders: () => invoke<FolderSummary[]>("list_folders"),
  getFolderDetail: (folderId: number) =>
    invoke<FolderDetail>("get_folder_detail", { folderId }),
  listPhotos: (search?: string, limit?: number, offset?: number) =>
    invoke<PhotoSummary[]>("list_photos", {
      search: search ?? null,
      limit: limit ?? 25000,
      offset: offset ?? 0,
    }),
  getPhotoDetail: (photoId: number) =>
    invoke<PhotoDetail>("get_photo_detail", { photoId }),
  listScanErrors: () => invoke<ScanErrorEntry[]>("list_scan_errors"),

  getModelPacks: () => invoke<ModelPackStatus[]>("get_model_packs"),
  downloadModelPack: (packId: string) =>
    invoke<void>("download_model_pack", { packId }),
  deleteModelPack: (packId: string) =>
    invoke<void>("delete_model_pack", { packId }),

  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),
  getCacheStats: () => invoke<CacheStats>("get_cache_stats"),
  clearThumbnailCache: () => invoke<void>("clear_thumbnail_cache"),

  openInExplorer: (path: string) => invoke<void>("open_in_explorer", { path }),
  openInDefaultApp: (path: string) =>
    invoke<void>("open_in_default_app", { path }),
  openAppDataDir: () => invoke<void>("open_app_data_dir"),
};
