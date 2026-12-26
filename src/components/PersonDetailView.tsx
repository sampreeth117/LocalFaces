import { ArrowLeft, Check, Merge, Pencil, User, X } from "lucide-react";
import { useState } from "react";
import { avatarUrl } from "../api";
import { formatCount } from "../format";
import type { PersonDetail, PersonSummary, PhotoSummary } from "../types";
import { VirtualPhotoGrid } from "./VirtualPhotoGrid";

interface PersonDetailViewProps {
  detail: PersonDetail;
  allPeople: PersonSummary[];
  onBack: () => void;
  onRename: (personId: number, name: string) => Promise<void>;
  onMerge: (targetId: number, sourceIds: number[]) => Promise<void>;
  onDetachFace: (faceId: number, fileName: string) => Promise<void>;
  onOpenLightbox: (photos: PhotoSummary[], index: number) => void;
}

export function PersonDetailView({
  detail,
  allPeople,
  onBack,
  onRename,
  onMerge,
  onDetachFace,
  onOpenLightbox,
}: PersonDetailViewProps) {
  const { person, photos } = detail;
  const [editing, setEditing] = useState(false);
  const [nameInput, setNameInput] = useState(person.displayName);
  const [mergeOpen, setMergeOpen] = useState(false);
  const [selectedMergeIds, setSelectedMergeIds] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);

  const candidates = allPeople.filter((p) => p.id !== person.id);

  const submitRename = async () => {
    const trimmed = nameInput.trim();
    if (!trimmed) return;
    setBusy(true);
    try {
      await onRename(person.id, trimmed);
      setEditing(false);
    } finally {
      setBusy(false);
    }
  };

  const toggleMergeId = (id: number) => {
    setSelectedMergeIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id],
    );
  };

  const submitMerge = async () => {
    if (selectedMergeIds.length === 0) return;
    setBusy(true);
    try {
      await onMerge(person.id, selectedMergeIds);
      setSelectedMergeIds([]);
      setMergeOpen(false);
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <header className="page-header">
        <div style={{ display: "flex", alignItems: "center", gap: 14, minWidth: 0 }}>
          <button type="button" className="btn btn-ghost" onClick={onBack} aria-label="Back to People">
            <ArrowLeft size={16} /> Back
          </button>
          {person.coverFaceId ? (
            <img
              src={avatarUrl(person.coverFaceId)}
              alt=""
              style={{
                width: 48,
                height: 48,
                borderRadius: "9999px",
                objectFit: "cover",
                border: "2px solid var(--border-default)",
              }}
            />
          ) : (
            <div className="avatar-placeholder" style={{ width: 48, height: 48 }}>
              <User size={22} />
            </div>
          )}

          {editing ? (
            <form
              style={{ display: "flex", alignItems: "center", gap: 6 }}
              onSubmit={(e) => {
                e.preventDefault();
                void submitRename();
              }}
            >
              <input
                className="input"
                autoFocus
                aria-label="Person name"
                value={nameInput}
                onChange={(e) => setNameInput(e.target.value)}
              />
              <button type="submit" className="btn btn-primary btn-sm" disabled={busy}>
                <Check size={14} /> Save
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  setEditing(false);
                  setNameInput(person.displayName);
                }}
              >
                <X size={14} />
              </button>
            </form>
          ) : (
            <div className="page-title-group">
              <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <h1>{person.displayName}</h1>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  aria-label="Rename person"
                  onClick={() => {
                    setNameInput(person.displayName);
                    setEditing(true);
                  }}
                >
                  <Pencil size={14} />
                </button>
              </div>
              <p className="page-subtitle tabular">
                {formatCount(photos.length, "photo")} · {formatCount(person.faceCount, "face")}
              </p>
            </div>
          )}
        </div>

        <div className="header-actions">
          <button
            type="button"
            className="btn"
            disabled={candidates.length === 0}
            onClick={() => {
              setSelectedMergeIds([]);
              setMergeOpen(true);
            }}
          >
            <Merge size={15} /> Merge People
          </button>
        </div>
      </header>

      <div style={{ flex: 1, minHeight: 0, padding: "16px 24px" }}>
        {photos.length === 0 ? (
          <div className="empty-state">
            <h2>No photos left for this person</h2>
            <button type="button" className="btn" onClick={onBack}>
              Return to People
            </button>
          </div>
        ) : (
          <VirtualPhotoGrid
            items={photos.map((item) => ({ photo: item.photo, faceId: item.faceId }))}
            onOpenPhoto={(idx) =>
              onOpenLightbox(
                photos.map((item) => item.photo),
                idx,
              )
            }
            onDetachFace={(faceId, fileName) => void onDetachFace(faceId, fileName)}
          />
        )}
      </div>

      {mergeOpen && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="merge-title">
          <div className="modal-card">
            <div className="modal-header">
              <h2 id="merge-title">Merge into {person.displayName}</h2>
              <button type="button" className="btn btn-ghost btn-sm" aria-label="Close" onClick={() => setMergeOpen(false)}>
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <p style={{ margin: 0, fontSize: 13, color: "var(--text-secondary)" }}>
                Select other groups that show the same person. All of their faces will be combined into{" "}
                <strong>{person.displayName}</strong>.
              </p>
              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(120px, 1fr))", gap: 8 }}>
                {candidates.map((c) => {
                  const selected = selectedMergeIds.includes(c.id);
                  return (
                    <button
                      key={c.id}
                      type="button"
                      className="person-card"
                      aria-pressed={selected}
                      style={{
                        borderColor: selected ? "var(--accent)" : "var(--border-default)",
                        background: selected ? "var(--accent-soft)" : "var(--bg-surface)",
                      }}
                      onClick={() => toggleMergeId(c.id)}
                    >
                      {c.coverFaceId ? (
                        <img
                          className="avatar-circle"
                          style={{ width: 64, height: 64 }}
                          src={avatarUrl(c.coverFaceId)}
                          alt={c.displayName}
                        />
                      ) : (
                        <div className="avatar-placeholder" style={{ width: 64, height: 64 }}>
                          <User size={24} />
                        </div>
                      )}
                      <span className="person-name" style={{ fontSize: 12 }}>
                        {c.displayName}
                      </span>
                      <span className="person-count">{c.photoCount}</span>
                    </button>
                  );
                })}
              </div>
            </div>
            <div className="modal-footer">
              <button type="button" className="btn" onClick={() => setMergeOpen(false)}>
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-primary"
                disabled={selectedMergeIds.length === 0 || busy}
                onClick={() => void submitMerge()}
              >
                Merge {selectedMergeIds.length > 0 ? `(${selectedMergeIds.length})` : ""}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
