/** 字节格式化：自动选择单位，保留一位小数。 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const rounded = unit === 0 ? value : Math.round(value * 10) / 10;
  return `${rounded} ${units[unit]}`;
}

export function throughput(rate: number, bits = false): string {
  if (rate > 0 && rate < 50_000 && !bits) return (rate / 1000).toFixed(1) + " kB/s";
  if (rate > 0 && rate < 6250 && bits) return ((rate * 8) / 1000).toFixed(1) + " kbps";
  if (bits) return ((rate * 8) / 1_000_000).toFixed(1) + " Mbps";
  return (rate / 1_000_000).toFixed(1) + " MB/s";
}
export function duration(ms: number): string {
  if (ms > 0 && ms < 1000) return Math.max(1, Math.floor(ms)) + " ms";
  const seconds = Math.max(0, Math.floor(ms / 1000));
  const pad = (n: number) => String(n).padStart(2, "0");
  return (
    (seconds >= 3600 ? pad(Math.floor(seconds / 3600)) + ":" : "") +
    pad(Math.floor(seconds / 60) % 60) +
    ":" +
    pad(seconds % 60)
  );
}
