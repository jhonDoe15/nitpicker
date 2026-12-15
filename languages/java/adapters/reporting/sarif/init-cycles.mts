import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';

const RULE = 'IC_INIT_CIRCULARITY';
const BETWEEN = /between (\S+) and (\S+?)\.?$/u;

type Pair = readonly [string, string];

function isPair(pair: Pair | undefined): pair is Pair {
  return pair !== undefined;
}

/** The two classes of a SpotBugs circularity finding: its message arguments, else the names its text gives. */
function pairOf(result: SarifResult): Pair | undefined {
  if (result.ruleId !== RULE) {
    return undefined;
  }
  const [first, second] = (result.message?.arguments ?? []).filter(
    (value): value is string => typeof value === 'string',
  );
  if (first !== undefined && second !== undefined) {
    return [first, second];
  }
  const [, left, right] = BETWEEN.exec(result.message?.text ?? '') ?? [];
  return left === undefined || right === undefined ? undefined : [left, right];
}

function rootOf(parents: ReadonlyMap<string, string>, name: string): string {
  let current = name;
  let next = parents.get(current);
  while (next !== undefined && next !== current) {
    current = next;
    next = parents.get(current);
  }
  return current;
}

function grouped(results: readonly SarifResult[]): SarifResult[] {
  const pairs = results.map(pairOf);
  const read = pairs.filter(isPair);
  const parents = new Map<string, string>();
  for (const [first, second] of read) {
    parents.set(rootOf(parents, first), rootOf(parents, second));
  }
  const emitted = new Set<string>();
  return results.flatMap((result, at) => {
    const pair = pairs[at];
    if (pair === undefined) {
      return [result];
    }
    const root = rootOf(parents, pair[0]);
    if (emitted.has(root)) {
      return [];
    }
    emitted.add(root);
    const members = read.filter(([first]) => rootOf(parents, first) === root).flat();
    const cycle = [...new Set(members)].sort();
    const text = `Initialization circularity among ${cycle.length} classes: ${cycle.join(', ')}`;
    return [{ ...result, message: { ...result.message, text, arguments: cycle } }];
  });
}

/**
 * SpotBugs reports a static initialization cycle once per pair of classes in it (#4064): a cycle through ten
 * classes makes 45 findings with the same advice. The classes the pairs connect make one cycle, reported once, at
 * the place of its first pair, naming every class in it. A finding whose classes cannot be read stays as it is.
 */
export function withInitCyclesGrouped(log: SarifLog): SarifLog {
  return {
    ...log,
    runs: (log.runs ?? []).map((run) => ({ ...run, results: grouped(run.results ?? []) })),
  };
}
