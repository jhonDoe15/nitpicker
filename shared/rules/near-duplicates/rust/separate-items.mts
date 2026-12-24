import type { NearFinding, NearPair } from '../near-types.mts';
import { convertsOtherTypes } from './conversions.mts';
import { onlyHandOn } from './plain-bodies.mts';
import { differsInTable } from './tables.mts';

const RUST_FILE = /\.rs$/u;

export function isSeparateRustPair(finding: NearFinding, pair: NearPair): boolean {
  return (
    pair.every(({ file }) => RUST_FILE.test(file)) &&
    (onlyHandOn(pair) || convertsOtherTypes(pair) || differsInTable(finding, pair))
  );
}
