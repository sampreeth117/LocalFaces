import { HardDrive, X } from "lucide-react";
import { useState } from "react";
import type { SystemDrive } from "../types";

interface ScanDrivesModalProps {
  drives: SystemDrive[];
  excludedDirNames: string[];
  onClose: () => void;
  onConfirm: (selectedDrivePaths: string[]) => Promise<void>;
}

export function ScanDrivesModal({
  drives,
  excludedDirNames,
  onClose,
  onConfirm,
}: ScanDrivesModalProps) {
  const [selected, setSelected] = useState<string[]>(drives.map((d) => d.path));
  const [busy, setBusy] = useState(false);

  const toggle = (path: string) => {
    setSelected((prev) =>
      prev.includes(path) ? prev.filter((p) => p !== path) : [...prev, path],
    );
  };

  const handleStart = async () => {
    if (selected.length === 0) return;
    setBusy(true);
    try {
      await onConfirm(selected);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="scan-drives-title">
      <div className="modal-card">
        <div className="modal-header">
          <h2 id="scan-drives-title">Scan Drives (Read-Only)</h2>
          <button type="button" className="btn btn-ghost btn-sm" aria-label="Close" onClick={onClose}>
            <X size={16} />
          </button>
        </div>
        <div className="modal-body">
          <p style={{ margin: 0, fontSize: 13, color: "var(--text-secondary)" }}>
            Choose which drives LocalFaces should search for images. Files are opened strictly read-only.
          </p>

          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {drives.map((d) => {
              const checked = selected.includes(d.path);
              return (
                <label
                  key={d.path}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 10,
                    padding: "10px 12px",
                    border: `1px solid ${checked ? "var(--accent)" : "var(--border-default)"}`,
                    borderRadius: "var(--radius-sm)",
                    background: checked ? "var(--accent-soft)" : "var(--bg-surface)",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={() => toggle(d.path)}
                  />
                  <HardDrive size={16} aria-hidden="true" />
                  <div>
                    <div style={{ fontWeight: 600 }}>{d.label}</div>
                    <div style={{ fontSize: 12, color: "var(--text-muted)" }}>{d.path}</div>
                  </div>
                </label>
              );
            })}
          </div>

          <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
            <strong>Auto-skipped folders:</strong>{" "}
            {excludedDirNames.slice(0, 10).join(", ")}
            {excludedDirNames.length > 10 ? ` +${excludedDirNames.length - 10} more` : ""} (editable in Settings).
          </div>
        </div>
        <div className="modal-footer">
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={selected.length === 0 || busy}
            onClick={() => void handleStart()}
          >
            Start Scan ({selected.length})
          </button>
        </div>
      </div>
    </div>
  );
}
