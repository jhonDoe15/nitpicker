import { proveUnits, prepareUnit, type NearFinding } from './engine.mts';
import { createVocabulary } from './search/tokens.mts';
import { createKeyCache } from './tree/keys.mts';
import type { NearUnit, PreparedUnit } from './tree/tree-types.mts';

export function wholeMatchCheck(): (left: NearUnit, right: NearUnit) => NearFinding | undefined {
  const tokensOf = createVocabulary();
  const cachedKey = createKeyCache();
  const known = new Map<string, PreparedUnit>();
  function prepared(unit: NearUnit): PreparedUnit {
    const ready = known.get(unit.id) ?? prepareUnit(unit, tokensOf);
    known.set(unit.id, ready);
    return ready;
  }
  return (left, right) => {
    const finding = proveUnits([prepared(left), prepared(right)], {
      cachedKey,
      proveLogic: () => undefined,
    });
    return finding?.verdict === 'partial-run' ? undefined : finding;
  };
}
