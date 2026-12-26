import { AlertTriangle, Images, Search, X } from "lucide-react";
import { useEffect, useState } from "react";
import { formatCount } from "../format";
import type { PhotoSummary, ScanErrorEntry } from "../types";
import { VirtualPhotoGrid } from "./VirtualPhotoGrid";

interface AllPhotosViewProps {
  photos: PhotoSummary[];
  errorCount: number;
  scanErrors: ScanErrorEntry[];
  onSearchChange: (q: string) => void;
  onLoadErrors: () => void;
  onOpenLightbox: (photos: PhotoSummary[], index: number) => void;
}

export function AllPhotosView({
  photos,
  errorCount,
  scanErrors,
  onSearchChange,
  onLoadErrors,
  onOpenLightbox,
}: AllPhotosViewProps) {
  const [query, setQuery] = useState("");
  const [errorsOpen, setErrorsOpen] = useState(false);

  useEffect(() => {
    const id = window.setTimeout(() => onSearchChange(query), 180);
    return () => window.clearTimeout(id);
  }, [query, onSearchChange]);

  return (
    <>
      <header className="page-header">
        <div className="page-title-group">
          <h1>All Photos</h1>
          <p className="page-subtitle tabular">
            {formatCount(photos.length, "indexed photo")}
          </p>
        </div>
        <div className="header-actions">
          <div className="search-box">
            <Search size={14} aria-hidden="true" />
            <input
              className="input"
              type="search"
              placeholder="Filter by filename or folder…"
              aria-label="Filter photos by filename or folder"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          {errorCount > 0 && (
            <button
              type="button"
              className="btn"
              onClick={() => {
                onLoadErrors();
                setErrorsOpen(true);
              }}
            >
              <AlertTriangle size={14} style={{ color: "var(--warn)" }} />
              {formatCount(errorCount, "skipped file")}
            </button>
          )}
        </div>
      </header>

      <div style={{ flex: 1, minHeight: 0, padding: "16px 24px" }}>
        {photos.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon">
              <Images size={26} />
            </div>
            <h2>{query ? `No photos matching "${query}"` : "No indexed photos yet"}</h2>
            <p>
              {query
                ? "Try a different filename or folder path."
                : "Add a folder or scan your drives from People or Folders to populate your library."}
            </p>
            {query && (
              <button type="button" className="btn" onClick={() => setQuery("")}>
                Clear filter
              </button>
            )}
          </div>
        ) : (
          <VirtualPhotoGrid
            items={photos.map((photo) => ({ photo }))}
            onOpenPhoto={(idx) => onOpenLightbox(photos, idx)}
          />
        )}
      </div>

      {errorsOpen && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="errors-title">
          <div className="modal-card" style={{ maxWidth: 680 }}>
            <div className="modal-header">
              <h2 id="errors-title">Skipped Files ({scanErrors.length})</h2>
              <button type="button" className="btn btn-ghost btn-sm" aria-label="Close" onClick={() => setErrorsOpen(false)}>
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              {scanErrors.length === 0 ? (
                <p style={{ margin: 0, color: "var(--text-muted)" }}>No errors recorded.</p>
              ) : (
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>File</th>
                      <th>Reason</th>
                    </tr>
                  </thead>
                  <tbody>
                    {scanErrors.map((e) => (
                      <tr key={e.photoId}>
                        <td style={{ fontSize: 12, wordBreak: "break-all" }}>{e.filePath}</td>
                        <td style={{ fontSize: 12, color: "var(--danger)" }}>{e.errorMsg}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        </div>
      )}
    </>
  );
}
