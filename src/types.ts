export type ThemeMode = "system" | "light" | "dark";
export type ComputeBackend = "cpu" | "directml";
export type NavView = "people" | "folders" | "photos" | "settings";

export interface AppSettings {
  theme: ThemeMode;
  activeModelPack: string;
  clusterThreshold: number;
  detectionThreshold: number;
  computeBackend: ComputeBackend;
  excludedDirNames: string[];
}

export interface SystemDrive {
  path: string;
  label: string;
}

export interface RootEntry {
  id: number;
  path: string;
  label: string;
  isDrive: boolean;
  lastScannedAt: string | null;
  photoCount: number;
  totalSizeBytes: number;
}

export interface ScanProgress {
  running: boolean;
  paused: boolean;
  phase:
    | "idle"
    | "discovering"
    | "indexing"
    | "clustering"
    | "completed"
    | "cancelled"
    | "error";
  currentFile: string;
  discovered: number;
  processed: number;
  skippedUnchanged: number;
  facesFound: number;
  errors: number;
  activeBackend: string;
  message: string;
}

export interface LibraryStats {
  totalPhotos: number;
  indexedPhotos: number;
  errorPhotos: number;
  totalFaces: number;
  totalPeople: number;
  unassignedFaces: number;
  totalFolders: number;
  totalSizeBytes: number;
}

export interface PersonSummary {
  id: number;
  displayName: string;
  isNamed: boolean;
  coverFaceId: number | null;
  faceCount: number;
  photoCount: number;
}

export interface PhotoSummary {
  id: number;
  filePath: string;
  fileName: string;
  folderPath: string;
  ext: string;
  sizeBytes: number;
  width: number | null;
  height: number | null;
  takenAt: string | null;
  mtimeNs: number;
  faceCount: number;
  scanStatus: string;
}

export interface PersonPhotoItem {
  photo: PhotoSummary;
  faceId: number;
  detScore: number;
}

export interface PersonDetail {
  person: PersonSummary;
  photos: PersonPhotoItem[];
}

export interface FaceOverlay {
  id: number;
  photoId: number;
  personId: number | null;
  personName: string | null;
  bboxX: number;
  bboxY: number;
  bboxW: number;
  bboxH: number;
  detScore: number;
  isIgnored: boolean;
}

export interface PhotoDetail {
  photo: PhotoSummary;
  faces: FaceOverlay[];
  errorMsg: string | null;
}

export interface FolderSummary {
  id: number;
  rootId: number;
  path: string;
  name: string;
  parentPath: string | null;
  directPhotoCount: number;
  totalPhotoCount: number;
  totalSizeBytes: number;
  facesCount: number;
  noFacePhotoCount: number;
  earliestDate: string | null;
  latestDate: string | null;
}

export interface FolderDetail {
  folder: FolderSummary;
  subfolders: FolderSummary[];
  people: PersonSummary[];
  photos: PhotoSummary[];
}

export interface ScanErrorEntry {
  photoId: number;
  filePath: string;
  errorMsg: string;
}

export interface ModelPackStatus {
  id: string;
  name: string;
  description: string;
  detectorName: string;
  embedderName: string;
  embeddingDim: number;
  defaultThreshold: number;
  licenseSummary: string;
  totalSizeBytes: number;
  installed: boolean;
  active: boolean;
}

export interface ModelDownloadProgress {
  packId: string;
  fileName: string;
  downloadedBytes: number;
  totalBytes: number;
  done: boolean;
  status: string;
}

export interface CacheStats {
  dataDir: string;
  thumbnailsBytes: number;
  avatarsBytes: number;
  modelsBytes: number;
  dbBytes: number;
}
