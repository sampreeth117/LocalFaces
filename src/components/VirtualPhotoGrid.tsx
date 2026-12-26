import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useMemo, useRef, useState } from "react";
import { thumbUrl } from "../api";
import type { PhotoSummary } from "../types";

export interface GridPhotoEntry {
  photo: PhotoSummary;
  faceId?: number;
}

interface VirtualPhotoGridProps {
  items: GridPhotoEntry[];
  onOpenPhoto: (index: number) => void;
  onDetachFace?: (faceId: number, fileName: string) => void;
  minTileSize?: number;
  gap?: number;
}

export function VirtualPhotoGrid({
  items,
  onOpenPhoto,
  onDetachFace,
  minTileSize = 156,
  gap = 8,
}: VirtualPhotoGridProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const [containerWidth, setContainerWidth] = useState(800);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const update = () => setContainerWidth(Math.max(240, el.clientWidth));
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const { columns, tileSize, rowCount } = useMemo(() => {
    const cols = Math.max(2, Math.floor((containerWidth + gap) / (minTileSize + gap)));
    const size = Math.floor((containerWidth - gap * (cols - 1)) / cols);
    return {
      columns: cols,
      tileSize: Math.max(96, size),
      rowCount: Math.ceil(items.length / cols),
    };
  }, [containerWidth, minTileSize, gap, items.length]);

  const rowVirtualizer = useVirtualizer({
    count: rowCount,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => tileSize + gap,
    overscan: 4,
  });

  useEffect(() => {
    rowVirtualizer.measure();
  }, [tileSize, rowVirtualizer]);

  return (
    <div
      ref={scrollRef}
      style={{ height: "100%", overflowY: "auto", paddingRight: 4 }}
      role="region"
      aria-label="Photo grid"
    >
      <div
        style={{
          height: `${rowVirtualizer.getTotalSize()}px`,
          width: "100%",
          position: "relative",
        }}
      >
        {rowVirtualizer.getVirtualItems().map((vRow) => {
          const start = vRow.index * columns;
          const rowItems = items.slice(start, start + columns);
          return (
            <div
              key={vRow.key}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                transform: `translateY(${vRow.start}px)`,
                display: "grid",
                gridTemplateColumns: `repeat(${columns}, ${tileSize}px)`,
                gap: `${gap}px`,
                height: `${tileSize}px`,
              }}
            >
              {rowItems.map((entry, colIdx) => {
                const index = start + colIdx;
                return (
                  <div key={`${entry.photo.id}-${entry.faceId ?? "p"}`} className="photo-tile-wrap" style={{ height: tileSize }}>
                    <button
                      type="button"
                      className="photo-tile"
                      onClick={() => onOpenPhoto(index)}
                      aria-label={`Open ${entry.photo.fileName}`}
                    >
                      <img
                        src={thumbUrl(entry.photo.id)}
                        alt={entry.photo.fileName}
                        loading="lazy"
                        decoding="async"
                      />
                      <span className="photo-tile-overlay">
                        <span
                          style={{
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                            whiteSpace: "nowrap",
                            maxWidth: "75%",
                          }}
                        >
                          {entry.photo.fileName}
                        </span>
                        {entry.photo.faceCount > 0 && (
                          <span className="tabular">{entry.photo.faceCount}</span>
                        )}
                      </span>
                    </button>
                    {onDetachFace && typeof entry.faceId === "number" && (
                      <button
                        type="button"
                        className="detach-btn"
                        aria-label={`Remove ${entry.photo.fileName} from this person`}
                        onClick={(e) => {
                          e.stopPropagation();
                          onDetachFace(entry.faceId!, entry.photo.fileName);
                        }}
                      >
                        Not them
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
}
