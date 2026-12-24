import type { FactUnit } from '../../facts/typed/fact-types.mts';
import type { NearFinding, NearMatch, NearPair } from '../near-types.mts';
import { convertsOtherTypes } from './conversions.mts';
import { onlyHandOn } from './plain-bodies.mts';
import { differsInTable, placedTables } from './tables.mts';

const RUST_FILE = /\.rs$/u;

function isSeparate(
  finding: NearFinding,
  sides: { readonly pair: NearPair; readonly placed: ReadonlySet<string> },
): boolean {
  return onlyHandOn(sides.pair) || convertsOtherTypes(sides.pair) || differsInTable(finding, sides);
}

function isRustPair({ pair }: NearMatch): boolean {
  return pair.every(({ file }) => RUST_FILE.test(file));
}

export function withoutSeparateRustPairs(
  matches: readonly NearMatch[],
  units: readonly FactUnit[],
): NearMatch[] {
  const trees = matches.some(isRustPair) ? units.map(({ tree }) => tree) : [];
  const placed = placedTables(trees);
  return matches.filter(
    (match) => !(isRustPair(match) && isSeparate(match.finding, { pair: match.pair, placed })),
  );
}
