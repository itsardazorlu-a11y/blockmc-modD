export function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const u = ["KB", "MB", "GB"];
  let v = n / 1024, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${u[i]}`;
}
export const fmtSpeed = (bps: number) => `${fmtBytes(bps)}/s`;
export function fmtEta(s: number | null): string {
  if (s === null) return "…";
  if (s < 60) return `${s}s left`;
  if (s < 3600) return `${Math.floor(s / 60)}m ${s % 60}s left`;
  return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m left`;
}
export const pct = (done: number, total: number) => (total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0);

/** "4 days ago" style relative time from an ISO timestamp. Returns null when the date is missing or invalid. */
export function timeAgo(iso: string | null | undefined, lang = "en", now = Date.now()): string | null {
  if (!iso) return null;
  const ms = new Date(iso).getTime();
  if (Number.isNaN(ms)) return null;
  const diff = Math.max(0, now - ms);
  const sec = Math.round(diff / 1000);
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: "auto" });
  if (sec < 60) return rtf.format(-sec, "second");
  const min = Math.round(sec / 60);
  if (min < 60) return rtf.format(-min, "minute");
  const hour = Math.round(min / 60);
  if (hour < 24) return rtf.format(-hour, "hour");
  const day = Math.round(hour / 24);
  if (day < 30) return rtf.format(-day, "day");
  const month = Math.round(day / 30);
  if (month < 12) return rtf.format(-month, "month");
  return rtf.format(-Math.round(month / 12), "year");
}
