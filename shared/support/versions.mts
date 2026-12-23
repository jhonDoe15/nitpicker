import { SUPPORT, type SupportId } from './support-table.mts';

function numbers(version: string): number[] {
  return version
    .replace(/^v/u, '')
    .split('.')
    .map((part: string) => Number.parseInt(part, 10));
}

export function versionDifference(version: string, minimum: string): number {
  const actual = numbers(version);
  return (
    numbers(minimum)
      .map((part, index) => (actual[index] ?? 0) - part)
      .find((delta) => delta !== 0) ?? 0
  );
}

export function floorOf(id: SupportId): string {
  return SUPPORT[id].floor;
}

export function meetsFloor(id: SupportId, version: string): boolean {
  const difference = versionDifference(version, floorOf(id));
  return difference > 0 || (difference === 0 && !version.includes('-'));
}
