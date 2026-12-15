import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import { stableName } from '../../security/security-advice.mts';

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

/** The pair's classes in order, the key that picks a cycle's place independent of report order. */
function keyOf(pair: Pair): string {
  return [...pair].sort().join(' ');
}

type Member = { readonly member: SarifResult; readonly key: string };

/**
 * Whether a pair's result is the cycle's place ahead of another: by sorted pair names, then, for the same pair
 * reported twice, by file and by the whole result, so the choice never depends on report order.
 */
function before(next: Member, least: Member): boolean {
  const order = (member: Member): readonly string[] => [
    member.key,
    member.member.locations?.[0]?.physicalLocation?.artifactLocation?.uri ?? '\uffff',
    JSON.stringify(member.member),
  ];
  const [first, second] = [order(next), order(least)];
  const at = first.findIndex((part, index) => part !== second[index]);
  return at >= 0 && (first[at] ?? '') < (second[at] ?? '');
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
    const members = results.flatMap((member, index) => {
      const of = pairs[index];
      return of !== undefined && rootOf(parents, of[0]) === root
        ? [{ member, key: keyOf(of) }]
        : [];
    });
    const place = members.reduce((least, next) => (before(next, least) ? next : least)).member;
    const cycle = [...new Set(members.flatMap(({ key }) => key.split(' ')))].sort();
    const text = `Initialization circularity among ${cycle.length} classes: ${cycle.join(', ')}`;
    const subject = stableName(cycle.join(' '));
    return [
      {
        ...place,
        message: { ...place.message, text, arguments: cycle },
        partialFingerprints: { ...fingerprintsOf(place), 'nitpicker/subject': subject },
      },
    ];
  });
}

function fingerprintsOf(result: SarifResult): Record<string, unknown> {
  const fingerprints = result['partialFingerprints'];
  return typeof fingerprints === 'object' && fingerprints !== null ? { ...fingerprints } : {};
}

/**
 * SpotBugs reports a static initialization cycle as one finding per pair of classes in the cycle (#4064), each
 * with the same advice. The classes the pairs connect make one cycle, reported once, naming every class in it.
 * The cycle is its own finding: its identity (`nitpicker/subject`) is its sorted class names, and it sits at the
 * place of the pair whose sorted names come first, so neither moves when SpotBugs lists the pairs in another
 * order. A finding whose classes cannot be read stays as it is.
 */
export function withInitCyclesGrouped(log: SarifLog): SarifLog {
  return {
    ...log,
    runs: (log.runs ?? []).map((run) => ({ ...run, results: grouped(run.results ?? []) })),
  };
}
