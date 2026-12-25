import type { Span } from '../../../../adapters/near-duplicates/extract-types.mts';

export function captured(match: RegExpMatchArray, group: number): string {
  return match.slice(group, group + 1).join('');
}

export function spanOf(match: RegExpMatchArray, group: number): Span {
  const bounds = match.indices?.[group];
  return { start: Number(bounds?.[0]), end: Number(bounds?.[1]) };
}
