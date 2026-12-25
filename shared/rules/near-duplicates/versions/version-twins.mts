import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import type { NearMatch } from '../near-types.mts';
import { unitIdOf } from '../unit-id.mts';
import { BY_VERSION, isOtherVersion } from './version-folders.mts';

const VERSIONS = /\d+(?:[._]\d+)*(?=\/)/gu;

type Place = Pick<FactUnit, 'file' | 'name'>;
type Newest = (unit: Place) => string;

function placeOf({ file, name }: Place): string {
  return `${file.replaceAll(VERSIONS, '*')}#${name}`;
}

function newestVersions(units: readonly Place[]): Newest {
  const newest = new Map<string, Place>();
  for (const unit of units) {
    const known = newest.get(placeOf(unit));
    if (known === undefined || BY_VERSION.compare(known.file, unit.file) < 0) {
      newest.set(placeOf(unit), unit);
    }
  }
  return (unit) => {
    const last = present(newest.get(placeOf(unit)));
    return unitIdOf(isOtherVersion([unit, last]) ? last : unit);
  };
}

function pairKey([here, other]: readonly [string, string]): string {
  return JSON.stringify([here, other].sort(compareText));
}

export function withoutOlderVersions(
  matches: readonly NearMatch[],
  units: readonly Place[],
): NearMatch[] {
  const newestOf = newestVersions(units);
  const matched = new Set(
    matches.map(({ pair: [here, other] }) => pairKey([unitIdOf(here), unitIdOf(other)])),
  );
  return matches.filter(({ pair: [here, other] }) => {
    const own = pairKey([unitIdOf(here), unitIdOf(other)]);
    const newest = pairKey([newestOf(here), newestOf(other)]);
    return own === newest || !matched.has(newest);
  });
}
