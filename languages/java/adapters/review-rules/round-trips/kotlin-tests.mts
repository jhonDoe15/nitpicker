import { reachableNames } from '../../../../../shared/rules/round-trips/round-trips.mts';
import type { Span } from '../../kotlin/review-rules/tests/typed/discovery-types.mts';
import {
  discoverSuites,
  scanTestFile,
  testBodies,
} from '../../kotlin/review-rules/tests/discovery/test-units.mts';
import { functionsOf } from '../../kotlin/review-rules/tests/discovery/functions.mts';

const IDENTIFIER = /[A-Za-z_$][\w$]*/gu;

function helperTable(
  entries: readonly (readonly [string, Set<string>])[],
): Map<string, Set<string>> {
  const table = new Map<string, Set<string>>();
  for (const [name, names] of entries) {
    table.set(name, new Set([...(table.get(name) ?? []), ...names]));
  }
  return table;
}

function identifiers(code: string, { start, end }: Span): Set<string> {
  return new Set(code.slice(start, end).match(IDENTIFIER) ?? []);
}

export function kotlinTestNames(text: string): Set<string>[] {
  const scanned = scanTestFile(text);
  if (scanned === undefined) {
    return [];
  }
  const tests = testBodies(scanned, discoverSuites(scanned));
  const testOffsets = new Set(tests.map(({ offset }) => offset));
  const helpers = helperTable(
    functionsOf(scanned)
      .filter(({ offset }) => !testOffsets.has(offset))
      .map((fn): [string, Set<string>] => [fn.name, identifiers(scanned.code, fn.body)]),
  );
  return tests.map(({ body }) => reachableNames(identifiers(scanned.code, body), helpers));
}
