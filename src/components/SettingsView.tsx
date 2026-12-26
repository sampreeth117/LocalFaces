import { CheckCircle2, Download, FolderOpen, RefreshCw, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { formatBytes } from "../format";
import type {
  AppSettings,
  CacheStats,
  ComputeBackend,
  ModelDownloadProgress,
  ModelPackStatus,
  ThemeMode,
} from "../types";

interface SettingsViewProps {
  settings: AppSettings;
  modelPacks: ModelPackStatus[];
  cacheStats: CacheStats | null;
  downloadProgress: ModelDownloadProgress | null;
  onSaveSettings: (next: AppSettings) => Promise<void>;
  onDownloadPack: (packId: string) => Promise<void>;
  onDeletePack: (packId: string) => Promise<void>;
  onRecluster: () => Promise<void>;
  onClearThumbs: () => Promise<void>;
  onOpenAppDataDir: () => void;
}

export function SettingsView({
  settings,
  modelPacks,
  cacheStats,
  downloadProgress,
  onSaveSettings,
  onDownloadPack,
  onDeletePack,
  onRecluster,
  onClearThumbs,
  onOpenAppDataDir,
}: SettingsViewProps) {
  const [threshold, setThreshold] = useState(settings.clusterThreshold);
  const [excludedText, setExcludedText] = useState(settings.excludedDirNames.join(", "));
  const [reclustering, setReclustering] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    setThreshold(settings.clusterThreshold);
  }, [settings.clusterThreshold]);

  useEffect(() => {
    setExcludedText(settings.excludedDirNames.join(", "));
  }, [settings.excludedDirNames]);

  const setTheme = (theme: ThemeMode) => {
    void onSaveSettings({ ...settings, theme });
  };

  const setBackend = (computeBackend: ComputeBackend) => {
    void onSaveSettings({ ...settings, computeBackend });
  };

  const activatePack = async (pack: ModelPackStatus) => {
    await onSaveSettings({
      ...settings,
      activeModelPack: pack.id,
      clusterThreshold: pack.defaultThreshold,
    });
    setNotice(`Switched active model pack to ${pack.name}. Run Scan Now to index photos with this pack.`);
  };

  const saveThresholdAndRecluster = async () => {
    setReclustering(true);
    setNotice(null);
    try {
      await onSaveSettings({ ...settings, clusterThreshold: threshold });
      await onRecluster();
      setNotice("Re-grouped existing faces with the new similarity threshold.");
    } finally {
      setReclustering(false);
    }
  };

  const saveExcluded = async () => {
    const list = excludedText
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    await onSaveSettings({ ...settings, excludedDirNames: list });
    setNotice("Updated excluded folder names.");
  };

  const dlActive = downloadProgress && !downloadProgress.done;
  const dlPct =
    downloadProgress && downloadProgress.totalBytes > 0
      ? Math.min(100, Math.round((downloadProgress.downloadedBytes / downloadProgress.totalBytes) * 100))
      : 0;

  return (
    <>
      <header className="page-header">
        <div className="page-title-group">
          <h1>Settings</h1>
          <p className="page-subtitle">Appearance, open-licensed face models, clustering, and local cache</p>
        </div>
      </header>

      <div className="scroll-body">
        <div className="settings-grid">
          {notice && (
            <div className="banner banner-success">
              <span>{notice}</span>
              <button type="button" className="btn btn-sm" onClick={() => setNotice(null)}>
                Dismiss
              </button>
            </div>
          )}

          {/* Theme */}
          <section className="panel-card">
            <h2>Appearance</h2>
            <p className="panel-desc">Switch between light, dark, or match your Windows theme.</p>
            <div className="segmented" role="group" aria-label="Theme">
              {(["system", "light", "dark"] as ThemeMode[]).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={settings.theme === mode ? "active" : ""}
                  onClick={() => setTheme(mode)}
                >
                  {mode[0].toUpperCase() + mode.slice(1)}
                </button>
              ))}
            </div>
          </section>

          {/* Models */}
          <section className="panel-card">
            <h2>Face Detection &amp; Recognition Models</h2>
            <p className="panel-desc">
              Only MIT / Apache-2.0 open-license models are used. Weights are downloaded once from official sources, SHA-256 verified, and run 100% offline afterwards.
            </p>

            {modelPacks.map((pack) => {
              const isDownloading = dlActive && downloadProgress?.packId === pack.id;
              return (
                <div key={pack.id} className={`model-card ${pack.active ? "active" : ""}`}>
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}>
                    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      <strong>{pack.name}</strong>
                      <span className="tag tag-green">{pack.licenseSummary}</span>
                      <span className="tag tabular">{pack.embeddingDim}-D</span>
                      <span className="tag tabular">{formatBytes(pack.totalSizeBytes)}</span>
                      {pack.active && <span className="tag tag-blue">Active</span>}
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      {pack.installed ? (
                        <>
                          {!pack.active && (
                            <button type="button" className="btn btn-sm btn-primary" onClick={() => void activatePack(pack)}>
                              Use Pack
                            </button>
                          )}
                          <button
                            type="button"
                            className="btn btn-sm btn-danger"
                            aria-label={`Delete ${pack.name} weights`}
                            onClick={() => void onDeletePack(pack.id)}
                          >
                            <Trash2 size={13} />
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="btn btn-sm btn-primary"
                          disabled={Boolean(dlActive)}
                          onClick={() => void onDownloadPack(pack.id)}
                        >
                          <Download size={13} />
                          {isDownloading ? `Downloading ${dlPct}%` : "Download"}
                        </button>
                      )}
                    </div>
                  </div>
                  <div style={{ fontSize: 13, color: "var(--text-secondary)" }}>{pack.description}</div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                    Detector: {pack.detectorName} · Embedder: {pack.embedderName}
                    {pack.installed && (
                      <span style={{ marginLeft: 8, color: "var(--success)", display: "inline-flex", alignItems: "center", gap: 4 }}>
                        <CheckCircle2 size={12} /> Verified on disk
                      </span>
                    )}
                  </div>
                  {isDownloading && (
                    <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                      <div className="progress-track">
                        <div className="progress-fill" style={{ width: `${dlPct}%` }} />
                      </div>
                      <span className="tabular" style={{ fontSize: 11, color: "var(--text-muted)" }}>
                        {downloadProgress.status} ({formatBytes(downloadProgress.downloadedBytes)} / {formatBytes(downloadProgress.totalBytes)})
                      </span>
                    </div>
                  )}
                </div>
              );
            })}
          </section>

          {/* Clustering & Compute */}
          <section className="panel-card">
            <h2>Grouping &amp; Compute</h2>
            <p className="panel-desc">
              Higher similarity threshold creates stricter, cleaner groups (fewer false merges). Lower threshold groups more varied angles together.
            </p>
            <div style={{ display: "flex", alignItems: "center", gap: 14, flexWrap: "wrap" }}>
              <input
                type="range"
                min={0.2}
                max={0.75}
                step={0.01}
                aria-label="Face similarity threshold"
                value={threshold}
                onChange={(e) => setThreshold(Number(e.target.value))}
                style={{ width: 240 }}
              />
              <span className="tabular" style={{ fontWeight: 600 }}>
                {threshold.toFixed(2)}
              </span>
              <button
                type="button"
                className="btn btn-sm btn-primary"
                disabled={reclustering}
                onClick={() => void saveThresholdAndRecluster()}
              >
                <RefreshCw size={13} />
                {reclustering ? "Re-grouping…" : "Apply & Re-group Faces"}
              </button>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: 12, marginTop: 6, flexWrap: "wrap" }}>
              <span style={{ fontSize: 13, fontWeight: 500 }}>Inference backend:</span>
              <div className="segmented" role="group" aria-label="Inference backend">
                <button
                  type="button"
                  className={settings.computeBackend === "cpu" ? "active" : ""}
                  onClick={() => setBackend("cpu")}
                >
                  CPU (Default)
                </button>
                <button
                  type="button"
                  className={settings.computeBackend === "directml" ? "active" : ""}
                  onClick={() => setBackend("directml")}
                >
                  DirectML GPU (fallback to CPU)
                </button>
              </div>
            </div>
          </section>

          {/* Exclusions */}
          <section className="panel-card">
            <h2>Excluded Folder Names</h2>
            <p className="panel-desc">
              Comma-separated folder names skipped automatically during directory and drive scans (case-insensitive).
            </p>
            <textarea
              className="input"
              rows={3}
              aria-label="Excluded folder names"
              style={{ height: "auto", padding: 10, resize: "vertical" }}
              value={excludedText}
              onChange={(e) => setExcludedText(e.target.value)}
            />
            <div>
              <button type="button" className="btn btn-sm" onClick={() => void saveExcluded()}>
                Save Exclusions
              </button>
            </div>
          </section>

          {/* Local Storage */}
          <section className="panel-card">
            <h2>Local Storage</h2>
            <p className="panel-desc">
              Original photo folders are strictly read-only. All LocalFaces data lives in your local Windows app data directory.
            </p>
            {cacheStats && (
              <>
                <div style={{ fontSize: 12, fontFamily: "Consolas, monospace", color: "var(--text-muted)", wordBreak: "break-all" }}>
                  {cacheStats.dataDir}
                </div>
                <div className="stats-strip" style={{ margin: 0 }}>
                  <div className="stat-card">
                    <div className="stat-label">SQLite index</div>
                    <div className="stat-value">{formatBytes(cacheStats.dbBytes)}</div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Thumbnails</div>
                    <div className="stat-value">{formatBytes(cacheStats.thumbnailsBytes)}</div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Face avatars</div>
                    <div className="stat-value">{formatBytes(cacheStats.avatarsBytes)}</div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Models</div>
                    <div className="stat-value">{formatBytes(cacheStats.modelsBytes)}</div>
                  </div>
                </div>
              </>
            )}
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <button type="button" className="btn btn-sm" onClick={onOpenAppDataDir}>
                <FolderOpen size={13} /> Open App Data Folder
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  void onClearThumbs().then(() => setNotice("Thumbnail cache cleared (rebuilds on demand)."));
                }}
              >
                <Trash2 size={13} /> Clear Thumbnail Cache
              </button>
            </div>
          </section>
        </div>
      </div>
    </>
  );
}
