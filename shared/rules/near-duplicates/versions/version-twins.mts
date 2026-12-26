import { addToGroup } from '../../../lists/lists.mts';
import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { NearMatch, NearSide } from '../near-types.mts';
import { unitIdOf } from '../unit-id.mts';
import { BY_VERSION, isOtherVersion } from './version-folders.mts';

const VERSIONS = /\d+(?:[._]\d+)*(?=\/)/gu;

type Pair = NearMatch['pair'];
type WholeCopyCheck = (first: string, other: string) => boolean;

function placeOf({ file, name }: NearSide): string {
  return `${file.replaceAll(VERSIONS, '*')}#${name}`;
}

function placesOf({ pair }: NearMatch): string {
  return JSON.stringify(pair.map(placeOf).sort(compareText));
}

function isNewerTwin(unit: NearSide, twin: NearSide): boolean {
  return (
    placeOf(unit) === placeOf(twin) &&
    isOtherVersion([unit, twin]) &&
    BY_VERSION.compare(unit.file, twin.file) < 0
  );
}

function isRepeatedBy(older: Pair, newer: Pair, isWholeCopy: WholeCopyCheck): boolean {
  const twins = [
    { unit: older[0], twin: newer[0] },
    { unit: older[1], twin: newer[1] },
  ].filter(({ unit, twin }) => unitIdOf(unit) !== unitIdOf(twin));
  return (
    twins.length > 0 &&
    twins.every(({ unit, twin }) => isNewerTwin(unit, twin)) &&
    twins.every(({ unit, twin }) => isWholeCopy(unitIdOf(unit), unitIdOf(twin)))
  );
}

export function withoutOlderVersions(
  matches: readonly NearMatch[],
  isWholeCopy: WholeCopyCheck,
): NearMatch[] {
  const byPlaces = new Map<string, NearMatch[]>();
  for (const match of matches) {
    addToGroup(byPlaces, placesOf(match), match);
  }
  return matches.filter((match) => {
    const twins = present(byPlaces.get(placesOf(match))).map(({ pair }) => pair);
    return !twins.some(
      ([here, other]) =>
        isRepeatedBy(match.pair, [here, other], isWholeCopy) ||
        isRepeatedBy(match.pair, [other, here], isWholeCopy),
    );
  });
}
