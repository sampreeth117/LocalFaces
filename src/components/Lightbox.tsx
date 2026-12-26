import {
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  Eye,
  EyeOff,
  FolderOpen,
  UserMinus,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api, avatarUrl, photoUrl } from "../api";
import { formatBytes, formatDateShort } from "../format";
import type { PersonSummary, PhotoDetail, PhotoSummary } from "../types";

interface LightboxProps {
  photos: PhotoSummary[];
  index: number;
  allPeople: PersonSummary[];
  onClose: () => void;
  onNavigate: (newIndex: number) => void;
  onOpenPerson: (personId: number) => void;
  onDetachFace: (faceId: number) => Promise<void>;
  onAssignFace: (faceId: number, personId: number) => Promise<void>;
}

export function Lightbox({
  photos,
  index,
  allPeople,
  onClose,
  onNavigate,
  onOpenPerson,
  onDetachFace,
  onAssignFace,
}: LightboxProps) {
  const current = photos[index];
  const [detail, setDetail] = useState<PhotoDetail | null>(null);
  const [showBoxes, setShowBoxes] = useState(true);

  useEffect(() => {
    if (!current) return;
    let cancelled = false;
    setDetail(null);
    api
      .getPhotoDetail(current.id)
      .then((d) => {
        if (!cancelled) setDetail(d);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [current?.id]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "ArrowLeft" && index > 0) onNavigate(index - 1);
      if (e.key === "ArrowRight" && index < photos.length - 1) onNavigate(index + 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [index, photos.length, onClose, onNavigate]);

  if (!current) return null;

  const refreshDetail = async () => {
    const d = await api.getPhotoDetail(current.id);
    setDetail(d);
  };

  return (
    <div className="lightbox-backdrop" role="dialog" aria-modal="true" aria-label={current.fileName}>
      <div className="lightbox-stage">
        {index > 0 && (
          <button
            type="button"
            className="lightbox-nav"
            style={{ left: 12 }}
            aria-label="Previous photo"
            onClick={() => onNavigate(index - 1)}
          >
            <ChevronLeft size={20} />
          </button>
        )}

        <div className="lightbox-img-wrap">
          <img src={photoUrl(current.id)} alt={current.fileName} />
          {showBoxes &&
            detail?.faces.map((face) => (
              <div
                key={face.id}
                className="face-box"
                style={{
                  left: `${face.bboxX * 100}%`,
                  top: `${face.bboxY * 100}%`,
                  width: `${face.bboxW * 100}%`,
                  height: `${face.bboxH * 100}%`,
                }}
              >
                <span className="face-box-label">
                  {face.personName ?? (face.isIgnored ? "Detached" : "Unassigned")}
                </span>
              </div>
            ))}
        </div>

        {index < photos.length - 1 && (
          <button
            type="button"
            className="lightbox-nav"
            style={{ right: 12 }}
            aria-label="Next photo"
            onClick={() => onNavigate(index + 1)}
          >
            <ChevronRight size={20} />
          </button>
        )}
      </div>

      <aside className="lightbox-sidebar">
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span className="tabular" style={{ fontSize: 12, color: "#9ba3b2" }}>
            {index + 1} / {photos.length.toLocaleString()}
          </span>
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className="btn btn-sm"
              aria-label={showBoxes ? "Hide face boxes" : "Show face boxes"}
              onClick={() => setShowBoxes((s) => !s)}
            >
              {showBoxes ? <EyeOff size={14} /> : <Eye size={14} />}
            </button>
            <button type="button" className="btn btn-sm" aria-label="Close viewer" onClick={onClose}>
              <X size={14} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void api.openInDefaultApp(current.filePath)}
          >
            <ExternalLink size={13} /> Open Original
          </button>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => void api.openInExplorer(current.filePath)}
          >
            <FolderOpen size={13} /> Show in Explorer
          </button>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
          <div className="meta-row">
            <span>File</span>
            <strong>{current.fileName}</strong>
          </div>
          <div className="meta-row">
            <span>Path</span>
            <span style={{ fontSize: 11, fontFamily: "Consolas, monospace" }}>{current.filePath}</span>
          </div>
          <div className="meta-row">
            <span>Details</span>
            <span className="tabular">
              {current.width && current.height ? `${current.width} × ${current.height} · ` : ""}
              {formatBytes(current.sizeBytes)} · {current.ext.toUpperCase()}
            </span>
          </div>
          <div className="meta-row">
            <span>Date taken</span>
            <span>{formatDateShort(current.takenAt)}</span>
          </div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <h3 style={{ margin: 0, fontSize: 13 }}>
            Faces ({detail?.faces.length ?? current.faceCount})
          </h3>
          {detail && detail.faces.length === 0 && (
            <div style={{ fontSize: 12, color: "#8f99ad" }}>No faces detected in this photo.</div>
          )}
          {detail?.faces.map((face) => (
            <div
              key={face.id}
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 6,
                padding: 8,
                borderRadius: "var(--radius-sm)",
                background: "#1c212c",
                border: "1px solid #2b3242",
              }}
            >
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <img
                  src={avatarUrl(face.id)}
                  alt=""
                  style={{ width: 32, height: 32, borderRadius: "9999px", objectFit: "cover" }}
                />
                <div style={{ flex: 1, minWidth: 0 }}>
                  {face.personId ? (
                    <button
                      type="button"
                      style={{
                        background: "none",
                        border: "none",
                        color: "#93c5fd",
                        padding: 0,
                        fontWeight: 600,
                        cursor: "pointer",
                        textAlign: "left",
                      }}
                      onClick={() => {
                        onClose();
                        onOpenPerson(face.personId!);
                      }}
                    >
                      {face.personName}
                    </button>
                  ) : (
                    <span style={{ fontSize: 12, color: "#a7b0bf" }}>
                      {face.isIgnored ? "Detached face" : "Unassigned"}
                    </span>
                  )}
                  <div className="tabular" style={{ fontSize: 11, color: "#7f899c" }}>
                    {Math.round(face.detScore * 100)}% confidence
                  </div>
                </div>
                {face.personId && (
                  <button
                    type="button"
                    className="btn btn-sm"
                    title="Remove from this person"
                    onClick={() => {
                      void onDetachFace(face.id).then(refreshDetail);
                    }}
                  >
                    <UserMinus size={12} />
                  </button>
                )}
              </div>

              {allPeople.length > 0 && (
                <select
                  aria-label="Assign face to person"
                  value={face.personId ?? ""}
                  style={{
                    height: 28,
                    fontSize: 12,
                    borderRadius: 4,
                    background: "#131720",
                    border: "1px solid #323949",
                    color: "#eef1f6",
                    padding: "0 6px",
                  }}
                  onChange={(e) => {
                    const pid = Number(e.target.value);
                    if (pid > 0) {
                      void onAssignFace(face.id, pid).then(refreshDetail);
                    }
                  }}
                >
                  <option value="">Assign to person…</option>
                  {allPeople.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.displayName}
                    </option>
                  ))}
                </select>
              )}
            </div>
          ))}
        </div>
      </aside>
    </div>
  );
}
