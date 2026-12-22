import type { PreparedUnit } from '../tree/tree-types.mts';
import { present } from '../tree/nodes.mts';
import type { NearFinding, SkippedPair } from '../engine.mts';
import { candidatePairs } from './candidates.mts';

type Pair = readonly [PreparedUnit, PreparedUnit];

export function idsOf(pair: Pair): string {
  return pair.map(({ unit }) => unit.id).join('\n');
}

function scopeTest(
  list: readonly PreparedUnit[],
  changed: ReadonlySet<string> | undefined,
): (index: number) => boolean {
  return (index) => changed === undefined || changed.has(present(list[index]).unit.id);
}

export function pairsIn(
  list: readonly PreparedUnit[],
  changed: ReadonlySet<string> | undefined,
): [PreparedUnit, PreparedUnit][] {
  const pairs = candidatePairs(list, scopeTest(list, changed));
  return pairs.map(([first, second]) => [present(list[first]), present(list[second])]);
}

export function inlinedPair(
  pair: Pair,
  variants: ReadonlyMap<string, PreparedUnit>,
): [PreparedUnit, PreparedUnit] | undefined {
  const [first, second] = pair;
  const sides: [PreparedUnit, PreparedUnit] = [
    variants.get(first.unit.id) ?? first,
    variants.get(second.unit.id) ?? second,
  ];
  return sides[0] !== first || sides[1] !== second ? sides : undefined;
}

export function attempted(
  pair: Pair,
  onSkipped: (skipped: SkippedPair) => void,
  compare: () => NearFinding | undefined,
): NearFinding | undefined {
  try {
    return compare();
  } catch (error) {
    onSkipped({
      units: pair.map(({ unit }) => unit.id),
      reason: error instanceof Error ? error.message : String(error),
    });
    return undefined;
  }
}
