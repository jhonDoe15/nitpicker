import type { SarifLog, SarifResult } from '../../../jpa/jpa-types.mts';
import { stableName } from '../../../security/security-advice.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';

const RULE = 'IC_INIT_CIRCULARITY';
const BETWEEN = /between (\S+) and (\S+?)\.?$/u;

type Pair = readonly [string, string];

function isPair(pair: Pair | undefined): pair is Pair {
  return pair !== undefined;
}

function pairFromArguments(result: SarifResult): Pair | undefined {
  const [first, second] = (result.message?.arguments ?? []).filter(
    (value): value is string => typeof value === 'string',
  );
  return first !== undefined && second !== undefined ? [first, second] : undefined;
}

function pairFromText(result: SarifResult): Pair | undefined {
  const [, left, right] = BETWEEN.exec(result.message?.text ?? '') ?? [];
  return left === undefined || right === undefined ? undefined : [left, right];
}

function circularPairOf(result: SarifResult): Pair | undefined {
  return result.ruleId === RULE ? (pairFromArguments(result) ?? pairFromText(result)) : undefined;
}

function rootOf(parents: ReadonlyMap<string, string>, name: string): string {
  const chain = chainOf(name, (current) => {
    const parent = parents.get(current);
    return parent === current ? undefined : parent;
  });
  return chain.reduce((_, node) => node, name);
}

function sortedPairKey(pair: Pair): string {
  return [...pair].sort().join(' ');
}

type Member = { readonly member: SarifResult; readonly key: string };

const PART_SEPARATOR_BELOW_ANY_CHARACTER = '\u0000';
const NO_FILE_SORTS_LAST = '\uffff';

function placeOrderByPairThenFileThenResult(member: Member): string {
  return [
    member.key,
    member.member.locations?.[0]?.physicalLocation?.artifactLocation?.uri ?? NO_FILE_SORTS_LAST,
    JSON.stringify(member.member),
  ].join(PART_SEPARATOR_BELOW_ANY_CHARACTER);
}

function placedBefore(next: Member, least: Member): boolean {
  return placeOrderByPairThenFileThenResult(next) < placeOrderByPairThenFileThenResult(least);
}

function grouped(results: readonly SarifResult[]): SarifResult[] {
  const pairs = results.map(circularPairOf);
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
        ? [{ member, key: sortedPairKey(of) }]
        : [];
    });
    const place = members.reduce((least, next) =>
      placedBefore(next, least) ? next : least,
    ).member;
    const cycle = [...new Set(members.flatMap(({ key }) => key.split(' ')))].sort();
    const text = `Initialization circularity among ${String(cycle.length)} classes: ${cycle.join(', ')}`;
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

export function fingerprintsOf(result: SarifResult): Record<string, unknown> {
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
