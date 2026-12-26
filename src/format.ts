export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let u = 0;
  while (val >= 1024 && u < units.length - 1) {
    val /= 1024;
    u += 1;
  }
  return `${val >= 10 || u === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[u]}`;
}

export function formatCount(n: number, singular: string, plural?: string): string {
  const word = n === 1 ? singular : (plural ?? `${singular}s`);
  return `${n.toLocaleString()} ${word}`;
}

export function formatDateShort(raw: string | null): string {
  if (!raw) return "Unknown date";
  const d = new Date(raw);
  if (Number.isNaN(d.getTime())) return raw.slice(0, 10);
  return d.toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function formatDateRange(start: string | null, end: string | null): string {
  if (!start && !end) return "No EXIF dates";
  if (start && end && start.slice(0, 10) !== end.slice(0, 10)) {
    return `${formatDateShort(start)} – ${formatDateShort(end)}`;
  }
  return formatDateShort(start ?? end);
}
