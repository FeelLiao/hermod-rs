import type { NetworkSettings } from '@/bridge/types';

const KiB = 1024, MiB = 1024 * KiB;
export const limits = {
  mtu: [1200, 1452, 'auto'],
  chunk: [256 * KiB, 4 * MiB, MiB],
  window: [8 * MiB, 256 * MiB, 64 * MiB],
  udpBuffer: [MiB, 64 * MiB, 16 * MiB],
  sliceSize: [4 * MiB, 64 * MiB, 4 * MiB],
  prefetch: [4, 64, 16],
  keepaliveSecs: [0, 60, 10],
  idleTimeoutSecs: [10, 300, 30],
} as const;
export type Key = keyof typeof limits;
export const keys = Object.keys(limits) as Key[];
export type Draft = Record<Key, string>;
const sizes = new Set<Key>(['chunk', 'window', 'udpBuffer', 'sliceSize']);
export function formatValue(key: Key, value: number | string) {
  if (sizes.has(key) && typeof value === 'number') {
    if (value % MiB === 0) return `${value / MiB}MiB`;
    if (value % KiB === 0) return `${value / KiB}KiB`;
  }
  return String(value);
}
export function draftOf(network?: NetworkSettings): Draft {
  return Object.fromEntries(keys.map(k => [k, formatValue(k, network?.[k] ?? limits[k][2])])) as Draft;
}
export function parseDraft(draft: Draft) {
  const patch: Partial<NetworkSettings> = {};
  const errors: Partial<Record<Key, 'range' | 'timeout'>> = {};
  for (const key of keys) {
    const raw = draft[key].trim();
    if (key === 'mtu' && raw.toLowerCase() === 'auto') { patch.mtu = 'auto'; continue; }
    const match = /^(\d+)(KiB|MiB)?$/.exec(raw);
    const unit = match?.[2];
    const value = Number(match?.[1]) * (unit === 'MiB' ? MiB : unit === 'KiB' ? KiB : 1);
    const [min, max] = limits[key];
    if (!Number.isSafeInteger(value) || value < min || value > max || (unit && !sizes.has(key))) {
      errors[key] = 'range';
    } else if (key === 'mtu') patch.mtu = String(value);
    else patch[key] = value;
  }
  if (patch.keepaliveSecs != null && patch.idleTimeoutSecs != null && patch.idleTimeoutSecs <= patch.keepaliveSecs) {
    errors.idleTimeoutSecs = 'timeout';
  }
  return { patch, errors };
}
