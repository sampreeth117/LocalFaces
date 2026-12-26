import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { AllPhotosView } from "./components/AllPhotosView";
import { FoldersView } from "./components/FoldersView";
import { Lightbox } from "./components/Lightbox";
import { PeopleView } from "./components/PeopleView";
import { PersonDetailView } from "./components/PersonDetailView";
import { ScanDrivesModal } from "./components/ScanDrivesModal";
import { SettingsView } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import type {
  AppSettings,
  CacheStats,
  FolderDetail,
  FolderSummary,
  LibraryStats,
  ModelDownloadProgress,
  ModelPackStatus,
  NavView,
  PersonDetail,
  PersonSummary,
  PhotoSummary,
  RootEntry,
  ScanErrorEntry,
  ScanProgress,
  SystemDrive,
} from "./types";

const DEFAULT_SCAN: ScanProgress = {
  running: false,
  paused: false,
  phase: "idle",
  currentFile: "",
  discovered: 0,
  processed: 0,
  skippedUnchanged: 0,
  facesFound: 0,
  errors: 0,
  activeBackend: "cpu",
  message: "",
};

export function App() {
  const [view, setView] = useState<NavView>("people");
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [stats, setStats] = useState<LibraryStats | null>(null);
  const [roots, setRoots] = useState<RootEntry[]>([]);
  const [people, setPeople] = useState<PersonSummary[]>([]);
  const [selectedPersonId, setSelectedPersonId] = useState<number | null>(null);
  const [personDetail, setPersonDetail] = useState<PersonDetail | null>(null);
  const [folders, setFolders] = useState<FolderSummary[]>([]);
  const [selectedFolderId, setSelectedFolderId] = useState<number | null>(null);
  const [folderDetail, setFolderDetail] = useState<FolderDetail | null>(null);
  const [photos, setPhotos] = useState<PhotoSummary[]>([]);
  const [photoSearch, setPhotoSearch] = useState("");
  const [scanErrors, setScanErrors] = useState<ScanErrorEntry[]>([]);
  const [modelPacks, setModelPacks] = useState<ModelPackStatus[]>([]);
  const [cacheStats, setCacheStats] = useState<CacheStats | null>(null);
  const [scan, setScan] = useState<ScanProgress>(DEFAULT_SCAN);
  const [downloadProgress, setDownloadProgress] = useState<ModelDownloadProgress | null>(null);
  const [drivesModalOpen, setDrivesModalOpen] = useState(false);
  const [drives, setDrives] = useState<SystemDrive[]>([]);
  const [lightbox, setLightbox] = useState<{ photos: PhotoSummary[]; index: number } | null>(null);
  const [toastError, setToastError] = useState<string | null>(null);

  const reportError = useCallback((err: unknown) => {
    const msg = typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
    setToastError(msg);
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [st, r, p, f, mp, cs, sc, set] = await Promise.all([
        api.getLibraryStats(),
        api.getRoots(),
        api.listPeople(),
        api.listFolders(),
        api.getModelPacks(),
        api.getCacheStats(),
        api.getScanStatus(),
        api.getSettings(),
      ]);
      setStats(st);
      setRoots(r);
      setPeople(p);
      setFolders(f);
      setModelPacks(mp);
      setCacheStats(cs);
      setScan(sc);
      setSettings(set);
      if (f.length > 0 && selectedFolderId === null) {
        setSelectedFolderId(f[0].id);
      }
    } catch (err) {
      reportError(err);
    }
  }, [reportError, selectedFolderId]);

  const refreshPhotos = useCallback(async (q: string) => {
    try {
      const list = await api.listPhotos(q);
      setPhotos(list);
    } catch (err) {
      reportError(err);
    }
  }, [reportError]);

  useEffect(() => {
    void refreshAll();
    void refreshPhotos("");
  }, []);

  useEffect(() => {
    void refreshPhotos(photoSearch);
  }, [photoSearch, refreshPhotos]);

  // Apply light/dark/system theme
  useEffect(() => {
    if (!settings) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved =
        settings.theme === "system" ? (mq.matches ? "dark" : "light") : settings.theme;
      document.documentElement.setAttribute("data-theme", resolved);
    };
    apply();
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings?.theme]);

  // Subscribe to backend events
  useEffect(() => {
    let mounted = true;
    const unsubs: (() => void)[] = [];

    listen<ScanProgress>("scan-progress", (ev) => {
      if (!mounted) return;
      setScan(ev.payload);
      if (!ev.payload.running && (ev.payload.phase === "completed" || ev.payload.phase === "cancelled")) {
        void refreshAll();
        void refreshPhotos(photoSearch);
      }
    }).then((u) => unsubs.push(u));

    listen("library-updated", () => {
      if (!mounted) return;
      void refreshAll();
      void refreshPhotos(photoSearch);
      if (selectedPersonId !== null) {
        api.getPersonDetail(selectedPersonId).then(setPersonDetail).catch(() => setSelectedPersonId(null));
      }
      if (selectedFolderId !== null) {
        api.getFolderDetail(selectedFolderId).then(setFolderDetail).catch(() => setSelectedFolderId(null));
      }
    }).then((u) => unsubs.push(u));

    listen<ModelDownloadProgress>("model-download-progress", (ev) => {
      if (!mounted) return;
      setDownloadProgress(ev.payload);
      if (ev.payload.done) {
        void api.getModelPacks().then(setModelPacks);
        void api.getCacheStats().then(setCacheStats);
      }
    }).then((u) => unsubs.push(u));

    return () => {
      mounted = false;
      for (const u of unsubs) u();
    };
  }, [photoSearch, refreshAll, refreshPhotos, selectedFolderId, selectedPersonId]);

  // Fetch person/folder details on selection change
  useEffect(() => {
    if (selectedPersonId === null) {
      setPersonDetail(null);
      return;
    }
    api
      .getPersonDetail(selectedPersonId)
      .then(setPersonDetail)
      .catch(() => {
        setSelectedPersonId(null);
        setPersonDetail(null);
      });
  }, [selectedPersonId]);

  useEffect(() => {
    if (selectedFolderId === null) {
      setFolderDetail(null);
      return;
    }
    api
      .getFolderDetail(selectedFolderId)
      .then(setFolderDetail)
      .catch(() => {
        setSelectedFolderId(null);
        setFolderDetail(null);
      });
  }, [selectedFolderId]);

  const activePack = modelPacks.find((p) => p.active);
  const activePackReady = Boolean(activePack?.installed);

  const handleAddFolder = async () => {
    try {
      const picked = await open({ directory: true, multiple: true, title: "Select photo folder(s)" });
      if (!picked) return;
      const paths = Array.isArray(picked) ? picked : [picked];
      for (const p of paths) {
        await api.addRoot(p, false);
      }
      await refreshAll();
    } catch (err) {
      reportError(err);
    }
  };

  const handleOpenScanDrives = async () => {
    try {
      const list = await api.getSystemDrives();
      setDrives(list);
      setDrivesModalOpen(true);
    } catch (err) {
      reportError(err);
    }
  };

  const handleStartScan = async (rootIds?: number[]) => {
    if (!activePackReady) {
      setView("settings");
      setToastError("Download a face model pack in Settings first.");
      return;
    }
    try {
      await api.startScan(rootIds);
    } catch (err) {
      reportError(err);
    }
  };

  const handleStartScanAllDrives = async (drivePaths: string[]) => {
    if (!activePackReady) {
      setView("settings");
      setToastError("Download a face model pack in Settings first.");
      return;
    }
    try {
      await api.startScanAllDrives(drivePaths);
      await refreshAll();
    } catch (err) {
      reportError(err);
    }
  };

  const handleNavigate = (next: NavView) => {
    setView(next);
    if (next === "people") setSelectedPersonId(null);
  };

  const openPerson = (personId: number) => {
    setView("people");
    setSelectedPersonId(personId);
  };

  return (
    <div className="app-shell">
      <Sidebar
        activeView={view}
        onNavigate={handleNavigate}
        stats={stats}
        scan={scan}
        onPauseScan={() => void api.pauseScan()}
        onResumeScan={() => void api.resumeScan()}
        onCancelScan={() => void api.cancelScan()}
      />

      <main className="main-area">
        {toastError && (
          <div className="banner banner-danger" style={{ margin: "12px 24px 0" }} role="alert">
            <span>{toastError}</span>
            <button type="button" className="btn btn-sm" onClick={() => setToastError(null)}>
              Dismiss
            </button>
          </div>
        )}

        {view === "people" && selectedPersonId !== null && personDetail ? (
          <PersonDetailView
            detail={personDetail}
            allPeople={people}
            onBack={() => setSelectedPersonId(null)}
            onRename={async (id, name) => {
              try {
                await api.renamePerson(id, name);
                const d = await api.getPersonDetail(id);
                setPersonDetail(d);
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
            onMerge={async (targetId, sourceIds) => {
              try {
                await api.mergePeople(targetId, sourceIds);
                const d = await api.getPersonDetail(targetId);
                setPersonDetail(d);
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
            onDetachFace={async (faceId) => {
              try {
                await api.detachFace(faceId);
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
            onOpenLightbox={(list, idx) => setLightbox({ photos: list, index: idx })}
          />
        ) : view === "people" ? (
          <PeopleView
            people={people}
            hasRoots={roots.length > 0}
            activePackReady={activePackReady}
            activePack={activePack}
            isScanning={scan.running}
            onSelectPerson={openPerson}
            onAddFolder={() => void handleAddFolder()}
            onOpenScanDrives={() => void handleOpenScanDrives()}
            onStartScan={() => void handleStartScan()}
            onOpenSettings={() => setView("settings")}
          />
        ) : view === "folders" ? (
          <FoldersView
            roots={roots}
            folders={folders}
            selectedFolderId={selectedFolderId}
            folderDetail={folderDetail}
            isScanning={scan.running}
            onSelectFolder={setSelectedFolderId}
            onAddFolder={() => void handleAddFolder()}
            onOpenScanDrives={() => void handleOpenScanDrives()}
            onRescanRoot={(rootId) => void handleStartScan([rootId])}
            onRemoveRoot={(rootId) => void api.removeRoot(rootId).then(refreshAll).catch(reportError)}
            onOpenInExplorer={(path) => void api.openInExplorer(path).catch(reportError)}
            onSelectPerson={openPerson}
            onOpenLightbox={(list, idx) => setLightbox({ photos: list, index: idx })}
          />
        ) : view === "photos" ? (
          <AllPhotosView
            photos={photos}
            errorCount={stats?.errorPhotos ?? 0}
            scanErrors={scanErrors}
            onSearchChange={setPhotoSearch}
            onLoadErrors={() => void api.listScanErrors().then(setScanErrors).catch(reportError)}
            onOpenLightbox={(list, idx) => setLightbox({ photos: list, index: idx })}
          />
        ) : settings ? (
          <SettingsView
            settings={settings}
            modelPacks={modelPacks}
            cacheStats={cacheStats}
            downloadProgress={downloadProgress}
            onSaveSettings={async (next) => {
              try {
                const saved = await api.updateSettings(next);
                setSettings(saved);
                setModelPacks(await api.getModelPacks());
              } catch (err) {
                reportError(err);
              }
            }}
            onDownloadPack={async (packId) => {
              try {
                await api.downloadModelPack(packId);
                await refreshAll();
              } catch (err) {
                reportError(err);
                setDownloadProgress(null);
              }
            }}
            onDeletePack={async (packId) => {
              try {
                await api.deleteModelPack(packId);
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
            onRecluster={async () => {
              try {
                await api.reclusterFaces();
                await refreshAll();
              } catch (err) {
                reportError(err);
              }
            }}
            onClearThumbs={async () => {
              try {
                await api.clearThumbnailCache();
                setCacheStats(await api.getCacheStats());
              } catch (err) {
                reportError(err);
              }
            }}
            onOpenAppDataDir={() => void api.openAppDataDir().catch(reportError)}
          />
        ) : null}
      </main>

      {drivesModalOpen && settings && (
        <ScanDrivesModal
          drives={drives}
          excludedDirNames={settings.excludedDirNames}
          onClose={() => setDrivesModalOpen(false)}
          onConfirm={handleStartScanAllDrives}
        />
      )}

      {lightbox && (
        <Lightbox
          photos={lightbox.photos}
          index={lightbox.index}
          allPeople={people}
          onClose={() => setLightbox(null)}
          onNavigate={(idx) => setLightbox({ ...lightbox, index: idx })}
          onOpenPerson={openPerson}
          onDetachFace={async (faceId) => {
            await api.detachFace(faceId);
            await refreshAll();
          }}
          onAssignFace={async (faceId, personId) => {
            await api.assignFaceToPerson(faceId, personId);
            await refreshAll();
          }}
        />
      )}
    </div>
  );
}
export default App;
