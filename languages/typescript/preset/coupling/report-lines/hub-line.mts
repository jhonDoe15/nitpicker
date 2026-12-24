import type { ModuleMetric } from '../typed/coupling-types.mts';

type Hub = Pick<ModuleMetric, 'fanIn' | 'fanOut' | 'instability'> & { readonly source: string };

export function hubLine(entry: Hub): string {
  const instability = typeof entry.instability === 'number' ? String(entry.instability) : 'N/A';
  return `${String(entry.fanIn)}\t${String(entry.fanOut)}\t${instability}\t${entry.source}`;
}
