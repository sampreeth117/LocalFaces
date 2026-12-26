import {
  FolderOpen,
  Images,
  Pause,
  Play,
  ScanFace,
  Settings,
  Square,
  Users,
} from "lucide-react";
import type { LibraryStats, NavView, ScanProgress } from "../types";

interface SidebarProps {
  activeView: NavView;
  onNavigate: (view: NavView) => void;
  stats: LibraryStats | null;
  scan: ScanProgress;
  onPauseScan: () => void;
  onResumeScan: () => void;
  onCancelScan: () => void;
}

export function Sidebar({
  activeView,
  onNavigate,
  stats,
  scan,
  onPauseScan,
  onResumeScan,
  onCancelScan,
}: SidebarProps) {
  const navItems: { id: NavView; label: string; icon: typeof Users; count?: number }[] = [
    { id: "people", label: "People", icon: Users, count: stats?.totalPeople },
    { id: "folders", label: "Folders", icon: FolderOpen, count: stats?.totalFolders },
    { id: "photos", label: "All Photos", icon: Images, count: stats?.indexedPhotos },
    { id: "settings", label: "Settings", icon: Settings },
  ];

  const pct =
    scan.discovered > 0
      ? Math.min(100, Math.round(((scan.processed + scan.skippedUnchanged) / scan.discovered) * 100))
      : 0;

  return (
    <aside className="sidebar" aria-label="Primary navigation">
      <div className="brand">
        <div className="brand-mark" aria-hidden="true">
          <ScanFace size={18} />
        </div>
        <div>
          <div className="brand-title">LocalFaces</div>
          <div className="brand-sub">100% local · read-only</div>
        </div>
      </div>

      <nav className="nav-list">
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = activeView === item.id;
          return (
            <button
              key={item.id}
              type="button"
              className={`nav-item ${active ? "active" : ""}`}
              aria-current={active ? "page" : undefined}
              onClick={() => onNavigate(item.id)}
            >
              <span className="nav-item-left">
                <Icon size={17} aria-hidden="true" />
                <span>{item.label}</span>
              </span>
              {typeof item.count === "number" && item.count > 0 && (
                <span className="nav-badge">{item.count.toLocaleString()}</span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="sidebar-footer">
        {(scan.running || scan.phase === "error" || scan.phase === "completed" || scan.phase === "cancelled") && (
          <div className="scan-widget" role="status" aria-live="polite">
            <div className="scan-widget-head">
              <span>
                {scan.running
                  ? scan.paused
                    ? "Paused"
                    : scan.phase === "discovering"
                    ? "Finding photos…"
                    : scan.phase === "clustering"
                    ? "Grouping faces…"
                    : `Indexing ${pct}%`
                  : scan.phase === "completed"
                  ? "Scan complete"
                  : scan.phase === "cancelled"
                  ? "Scan cancelled"
                  : "Scan error"}
              </span>
              {scan.running && (
                <span className="tabular" style={{ color: "var(--text-muted)" }}>
                  {scan.facesFound.toLocaleString()} faces
                </span>
              )}
            </div>

            {scan.running && (
              <>
                <div className="progress-track">
                  <div className="progress-fill" style={{ width: `${pct}%` }} />
                </div>
                <div className="scan-file" title={scan.currentFile || scan.message}>
                  {scan.currentFile || scan.message}
                </div>
                <div className="tabular" style={{ fontSize: 11, color: "var(--text-muted)" }}>
                  {scan.processed.toLocaleString()} scanned · {scan.skippedUnchanged.toLocaleString()} unchanged
                  {scan.errors > 0 ? ` · ${scan.errors} err` : ""}
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  {scan.paused ? (
                    <button type="button" className="btn btn-sm" onClick={onResumeScan}>
                      <Play size={12} /> Resume
                    </button>
                  ) : (
                    <button type="button" className="btn btn-sm" onClick={onPauseScan}>
                      <Pause size={12} /> Pause
                    </button>
                  )}
                  <button type="button" className="btn btn-sm btn-danger" onClick={onCancelScan}>
                    <Square size={12} /> Stop
                  </button>
                </div>
              </>
            )}

            {!scan.running && scan.message && (
              <div style={{ fontSize: 11, color: "var(--text-secondary)" }}>{scan.message}</div>
            )}
          </div>
        )}
      </div>
    </aside>
  );
}
