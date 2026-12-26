import { FolderPlus, HardDrive, Search, User, Users } from "lucide-react";
import { useMemo, useState } from "react";
import { avatarUrl } from "../api";
import { formatCount } from "../format";
import type { ModelPackStatus, PersonSummary } from "../types";

interface PeopleViewProps {
  people: PersonSummary[];
  hasRoots: boolean;
  activePackReady: boolean;
  activePack: ModelPackStatus | undefined;
  isScanning: boolean;
  onSelectPerson: (personId: number) => void;
  onAddFolder: () => void;
  onOpenScanDrives: () => void;
  onStartScan: () => void;
  onOpenSettings: () => void;
}

export function PeopleView({
  people,
  hasRoots,
  activePackReady,
  activePack,
  isScanning,
  onSelectPerson,
  onAddFolder,
  onOpenScanDrives,
  onStartScan,
  onOpenSettings,
}: PeopleViewProps) {
  const [query, setQuery] = useState("");
  const [sortBy, setSortBy] = useState<"count" | "name">("count");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = q
      ? people.filter((p) => p.displayName.toLowerCase().includes(q))
      : [...people];
    if (sortBy === "name") {
      list.sort((a, b) => a.displayName.localeCompare(b.displayName));
    } else {
      list.sort((a, b) => {
        if (a.isNamed !== b.isNamed) return a.isNamed ? -1 : 1;
        return b.photoCount - a.photoCount || a.displayName.localeCompare(b.displayName);
      });
    }
    return list;
  }, [people, query, sortBy]);

  return (
    <>
      <header className="page-header">
        <div className="page-title-group">
          <h1>People</h1>
          <p className="page-subtitle tabular">
            {people.length > 0
              ? `${formatCount(people.length, "person", "people")} grouped locally`
              : "Group photos automatically by face, 100% offline"}
          </p>
        </div>
        <div className="header-actions">
          {people.length > 0 && (
            <>
              <div className="search-box">
                <Search size={14} aria-hidden="true" />
                <input
                  className="input"
                  type="search"
                  placeholder="Filter people…"
                  aria-label="Filter people"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
              </div>
              <select
                className="input"
                aria-label="Sort people"
                value={sortBy}
                onChange={(e) => setSortBy(e.target.value as "count" | "name")}
              >
                <option value="count">Most photos</option>
                <option value="name">Name (A–Z)</option>
              </select>
            </>
          )}
          <button type="button" className="btn" onClick={onAddFolder}>
            <FolderPlus size={15} /> Add Folder
          </button>
          <button type="button" className="btn" onClick={onOpenScanDrives}>
            <HardDrive size={15} /> Scan Drives
          </button>
          {hasRoots && activePackReady && (
            <button type="button" className="btn btn-primary" disabled={isScanning} onClick={onStartScan}>
              {isScanning ? "Scanning…" : "Scan Now"}
            </button>
          )}
        </div>
      </header>

      <div className="scroll-body">
        {!activePackReady && (
          <div className="banner banner-warn">
            <span>
              Download the open-licensed <strong>{activePack?.name ?? "Standard Open"}</strong> face model once to enable offline face detection.
            </span>
            <button type="button" className="btn btn-sm btn-primary" onClick={onOpenSettings}>
              Open Model Setup
            </button>
          </div>
        )}

        {people.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon">
              <Users size={26} />
            </div>
            <h2>No people grouped yet</h2>
            <p>
              {!activePackReady
                ? "Start by downloading the Standard Open model pack (MIT + Apache-2.0, ~37 MB) in Settings, then add a photo folder."
                : !hasRoots
                ? "Add a photo folder or choose drives to scan. Your original photos stay strictly read-only."
                : "Click Scan Now to detect faces and group your photos completely locally."}
            </p>
            <div className="empty-actions">
              {!activePackReady && (
                <button type="button" className="btn btn-primary" onClick={onOpenSettings}>
                  Download Face Model
                </button>
              )}
              <button type="button" className={`btn ${activePackReady && !hasRoots ? "btn-primary" : ""}`} onClick={onAddFolder}>
                <FolderPlus size={15} /> Add Folder
              </button>
              <button type="button" className="btn" onClick={onOpenScanDrives}>
                <HardDrive size={15} /> Scan All Drives
              </button>
              {hasRoots && activePackReady && (
                <button type="button" className="btn btn-primary" disabled={isScanning} onClick={onStartScan}>
                  Start Scan
                </button>
              )}
            </div>
          </div>
        ) : filtered.length === 0 ? (
          <div className="empty-state">
            <h2>No matches for "{query}"</h2>
            <button type="button" className="btn" onClick={() => setQuery("")}>
              Clear filter
            </button>
          </div>
        ) : (
          <div className="people-grid">
            {filtered.map((person) => (
              <button
                key={person.id}
                type="button"
                className="person-card"
                onClick={() => onSelectPerson(person.id)}
              >
                {person.coverFaceId ? (
                  <img
                    className="avatar-circle"
                    src={avatarUrl(person.coverFaceId)}
                    alt={person.displayName}
                    loading="lazy"
                  />
                ) : (
                  <div className="avatar-placeholder" aria-hidden="true">
                    <User size={36} />
                  </div>
                )}
                <span className="person-name" title={person.displayName}>
                  {person.displayName}
                </span>
                <span className="person-count">{formatCount(person.photoCount, "photo")}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </>
  );
}
