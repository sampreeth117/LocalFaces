import {
  ChevronRight,
  ExternalLink,
  Folder,
  FolderOpen,
  FolderPlus,
  HardDrive,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { useMemo, useState } from "react";
import { avatarUrl } from "../api";
import { formatBytes, formatCount, formatDateRange } from "../format";
import type { FolderDetail, FolderSummary, PhotoSummary, RootEntry } from "../types";
import { VirtualPhotoGrid } from "./VirtualPhotoGrid";

interface FoldersViewProps {
  roots: RootEntry[];
  folders: FolderSummary[];
  selectedFolderId: number | null;
  folderDetail: FolderDetail | null;
  isScanning: boolean;
  onSelectFolder: (folderId: number) => void;
  onAddFolder: () => void;
  onOpenScanDrives: () => void;
  onRescanRoot: (rootId: number) => void;
  onRemoveRoot: (rootId: number) => void;
  onOpenInExplorer: (path: string) => void;
  onSelectPerson: (personId: number) => void;
  onOpenLightbox: (photos: PhotoSummary[], index: number) => void;
}

export function FoldersView({
  roots,
  folders,
  selectedFolderId,
  folderDetail,
  isScanning,
  onSelectFolder,
  onAddFolder,
  onOpenScanDrives,
  onRescanRoot,
  onRemoveRoot,
  onOpenInExplorer,
  onSelectPerson,
  onOpenLightbox,
}: FoldersViewProps) {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());

  const childrenMap = useMemo(() => {
    const map = new Map<string, FolderSummary[]>();
    for (const f of folders) {
      const key = (f.parentPath ?? "__root__").toLowerCase();
      const arr = map.get(key) ?? [];
      arr.push(f);
      map.set(key, arr);
    }
    return map;
  }, [folders]);

  const toggleExpand = (path: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      const k = path.toLowerCase();
      if (next.has(k)) next.delete(k);
      else next.add(k);
      return next;
    });
  };

  const renderTreeNodes = (parentKey: string, depth: number): React.ReactNode => {
    const nodes = childrenMap.get(parentKey) ?? [];
    return nodes.map((node) => {
      const nodeKey = node.path.toLowerCase();
      const hasChildren = (childrenMap.get(nodeKey)?.length ?? 0) > 0;
      const isOpen = depth === 0 || expanded.has(nodeKey);
      const active = selectedFolderId === node.id;
      return (
        <div key={node.id}>
          <button
            type="button"
            className={`tree-row ${active ? "active" : ""}`}
            style={{ paddingLeft: `${8 + depth * 14}px` }}
            onClick={() => {
              onSelectFolder(node.id);
              if (hasChildren && depth > 0) toggleExpand(node.path);
            }}
          >
            <span className="tree-row-name" title={node.path}>
              {hasChildren ? (
                <ChevronRight
                  size={13}
                  style={{
                    flexShrink: 0,
                    transform: isOpen ? "rotate(90deg)" : undefined,
                    transition: "transform 120ms ease",
                  }}
                />
              ) : (
                <span style={{ width: 13, flexShrink: 0 }} />
              )}
              {active ? <FolderOpen size={14} style={{ flexShrink: 0 }} /> : <Folder size={14} style={{ flexShrink: 0 }} />}
              <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{node.name}</span>
            </span>
            <span className="nav-badge">{node.totalPhotoCount.toLocaleString()}</span>
          </button>
          {hasChildren && isOpen && renderTreeNodes(nodeKey, depth + 1)}
        </div>
      );
    });
  };

  return (
    <>
      <header className="page-header">
        <div className="page-title-group">
          <h1>Folders</h1>
          <p className="page-subtitle tabular">
            {formatCount(roots.length, "source")} · {formatCount(folders.length, "indexed folder")}
          </p>
        </div>
        <div className="header-actions">
          <button type="button" className="btn" onClick={onAddFolder}>
            <FolderPlus size={15} /> Add Folder
          </button>
          <button type="button" className="btn" onClick={onOpenScanDrives}>
            <HardDrive size={15} /> Scan Drives
          </button>
        </div>
      </header>

      {roots.length === 0 ? (
        <div className="scroll-body">
          <div className="empty-state">
            <div className="empty-icon">
              <FolderOpen size={26} />
            </div>
            <h2>No folders added</h2>
            <p>Add any photo directory or drive to index it read-only and inspect folder details.</p>
            <div className="empty-actions">
              <button type="button" className="btn btn-primary" onClick={onAddFolder}>
                <FolderPlus size={15} /> Add Folder
              </button>
              <button type="button" className="btn" onClick={onOpenScanDrives}>
                <HardDrive size={15} /> Scan All Drives
              </button>
            </div>
          </div>
        </div>
      ) : (
        <div className="folders-split">
          <div className="folder-tree-pane">
            <div>
              <div style={{ fontSize: 11, fontWeight: 600, color: "var(--text-muted)", textTransform: "uppercase", letterSpacing: "0.04em", padding: "0 4px 6px" }}>
                Sources
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {roots.map((r) => (
                  <div
                    key={r.id}
                    style={{
                      padding: "8px 10px",
                      borderRadius: "var(--radius-sm)",
                      border: "1px solid var(--border-subtle)",
                      background: "var(--bg-rail)",
                      display: "flex",
                      flexDirection: "column",
                      gap: 4,
                    }}
                  >
                    <div style={{ fontWeight: 600, fontSize: 13, wordBreak: "break-all" }} title={r.path}>
                      {r.label}
                    </div>
                    <div style={{ fontSize: 11, color: "var(--text-muted)", wordBreak: "break-all" }}>
                      {r.path}
                    </div>
                    <div className="tabular" style={{ fontSize: 11, color: "var(--text-secondary)" }}>
                      {formatCount(r.photoCount, "photo")} · {formatBytes(r.totalSizeBytes)}
                    </div>
                    <div style={{ display: "flex", gap: 4, marginTop: 2 }}>
                      <button
                        type="button"
                        className="btn btn-sm"
                        disabled={isScanning}
                        onClick={() => onRescanRoot(r.id)}
                      >
                        <RefreshCw size={12} /> Rescan
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        aria-label={`Open ${r.path} in File Explorer`}
                        onClick={() => onOpenInExplorer(r.path)}
                      >
                        <ExternalLink size={12} />
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm btn-danger"
                        aria-label={`Remove ${r.path} from index`}
                        onClick={() => onRemoveRoot(r.id)}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            {folders.length > 0 && (
              <div>
                <div style={{ fontSize: 11, fontWeight: 600, color: "var(--text-muted)", textTransform: "uppercase", letterSpacing: "0.04em", padding: "0 4px 6px" }}>
                  Folder Tree
                </div>
                {renderTreeNodes("__root__", 0)}
              </div>
            )}
          </div>

          <div className="folder-detail-pane">
            {!folderDetail ? (
              <div className="empty-state" style={{ marginTop: 48 }}>
                <h2>Select a folder</h2>
                <p>Pick a folder from the tree on the left to view size, photo counts, dates, and people found inside.</p>
              </div>
            ) : (
              <div>
                <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 16, flexWrap: "wrap" }}>
                  <div style={{ minWidth: 0 }}>
                    <h2 style={{ margin: 0, fontSize: 18 }}>{folderDetail.folder.name}</h2>
                    <div
                      style={{
                        marginTop: 4,
                        fontSize: 12,
                        color: "var(--text-muted)",
                        fontFamily: "Consolas, ui-monospace, monospace",
                        wordBreak: "break-all",
                      }}
                    >
                      {folderDetail.folder.path}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => onOpenInExplorer(folderDetail.folder.path)}
                  >
                    <ExternalLink size={14} /> Open in Explorer
                  </button>
                </div>

                <div className="stats-strip">
                  <div className="stat-card">
                    <div className="stat-label">Total photos (incl. subfolders)</div>
                    <div className="stat-value">
                      {folderDetail.folder.totalPhotoCount.toLocaleString()}
                    </div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Direct photos here</div>
                    <div className="stat-value">
                      {folderDetail.folder.directPhotoCount.toLocaleString()}
                    </div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Total size</div>
                    <div className="stat-value">
                      {formatBytes(folderDetail.folder.totalSizeBytes)}
                    </div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Faces detected</div>
                    <div className="stat-value">
                      {folderDetail.folder.facesCount.toLocaleString()}
                    </div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Photos with no faces</div>
                    <div className="stat-value">
                      {folderDetail.folder.noFacePhotoCount.toLocaleString()}
                    </div>
                  </div>
                  <div className="stat-card">
                    <div className="stat-label">Date range</div>
                    <div className="stat-value" style={{ fontSize: 13 }}>
                      {formatDateRange(
                        folderDetail.folder.earliestDate,
                        folderDetail.folder.latestDate,
                      )}
                    </div>
                  </div>
                </div>

                {folderDetail.people.length > 0 && (
                  <section style={{ marginBottom: 22 }}>
                    <h3 style={{ margin: "0 0 10px", fontSize: 14 }}>
                      People in this folder ({folderDetail.people.length})
                    </h3>
                    <div className="pill-row">
                      {folderDetail.people.map((person) => (
                        <button
                          key={person.id}
                          type="button"
                          className="person-pill"
                          onClick={() => onSelectPerson(person.id)}
                        >
                          {person.coverFaceId && (
                            <img src={avatarUrl(person.coverFaceId)} alt="" />
                          )}
                          <span>{person.displayName}</span>
                          <span className="tabular" style={{ color: "var(--text-muted)" }}>
                            {person.photoCount}
                          </span>
                        </button>
                      ))}
                    </div>
                  </section>
                )}

                {folderDetail.subfolders.length > 0 && (
                  <section style={{ marginBottom: 22 }}>
                    <h3 style={{ margin: "0 0 8px", fontSize: 14 }}>
                      Subfolders ({folderDetail.subfolders.length})
                    </h3>
                    <table className="data-table">
                      <thead>
                        <tr>
                          <th>Folder</th>
                          <th style={{ textAlign: "right" }}>Photos</th>
                          <th style={{ textAlign: "right" }}>Faces</th>
                          <th style={{ textAlign: "right" }}>Size</th>
                          <th>Dates</th>
                        </tr>
                      </thead>
                      <tbody>
                        {folderDetail.subfolders.map((sub) => (
                          <tr
                            key={sub.id}
                            className="clickable"
                            onClick={() => onSelectFolder(sub.id)}
                          >
                            <td style={{ fontWeight: 500 }}>{sub.name}</td>
                            <td className="tabular" style={{ textAlign: "right" }}>
                              {sub.totalPhotoCount.toLocaleString()}
                            </td>
                            <td className="tabular" style={{ textAlign: "right" }}>
                              {sub.facesCount.toLocaleString()}
                            </td>
                            <td className="tabular" style={{ textAlign: "right" }}>
                              {formatBytes(sub.totalSizeBytes)}
                            </td>
                            <td style={{ color: "var(--text-muted)", fontSize: 12 }}>
                              {formatDateRange(sub.earliestDate, sub.latestDate)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </section>
                )}

                {folderDetail.photos.length > 0 && (
                  <section>
                    <h3 style={{ margin: "0 0 10px", fontSize: 14 }}>
                      Photos directly in this folder ({folderDetail.photos.length.toLocaleString()})
                    </h3>
                    <div style={{ height: 480 }}>
                      <VirtualPhotoGrid
                        items={folderDetail.photos.map((photo) => ({ photo }))}
                        onOpenPhoto={(idx) => onOpenLightbox(folderDetail.photos, idx)}
                        minTileSize={140}
                      />
                    </div>
                  </section>
                )}
              </div>
            )}
          </div>
        </div>
      )}
    </>
  );
}
