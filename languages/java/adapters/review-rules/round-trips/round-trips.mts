import { readFileSync } from 'node:fs';
import {
  isTestedPair,
  memberCall,
  roundTripMessage,
  shownMember,
} from '../../../../../shared/rules/round-trips/round-trips.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { ROUND_TRIP_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import { type MainSourceOptions, pathInside, projectSourceFiles } from '../java-sources.mts';
import { kotlinTestNames } from './kotlin-tests.mts';

type Half = { readonly name: string };
type Call = Half & { readonly isStatic: boolean };
type Pair = {
  readonly row: ReviewRow;
  readonly owner: string | undefined;
  readonly earlier: Half;
  readonly later: Half;
  readonly inner: Call;
  readonly outer: Call;
};

function callOf(value: unknown): Call {
  return { name: textOf(fieldOf(value, 'name')), isStatic: fieldOf(value, 'static') === true };
}

function pairOf(row: ReviewRow): Pair {
  const { owner, earlier, later, inner, outer } = row.data;
  return {
    row,
    owner: textOf(owner) === '' ? undefined : textOf(owner),
    earlier: { name: textOf(earlier) },
    later: { name: textOf(later) },
    inner: callOf(inner),
    outer: callOf(outer),
  };
}

function withoutKotlinTests(
  projectRoot: string,
  { projects, kotlin, policy }: MainSourceOptions,
  pairs: readonly Pair[],
): readonly Pair[] {
  if (!kotlin || pairs.length === 0) {
    return pairs;
  }
  const files = projectSourceFiles(projectRoot, {
    projects,
    kotlin,
    exclude: policy?.exclude,
    test: true,
  });
  const tests = [...files.keys()]
    .filter((file) => file.endsWith('.kt'))
    .flatMap((file) => kotlinTestNames(readFileSync(pathInside(projectRoot, file), 'utf8')));
  return pairs.filter((pair) => !isTestedPair(tests, pair));
}

function example({ owner, inner, outer }: Pair): string {
  return `assertEquals(value, ${memberCall(owner, outer, memberCall(owner, inner, 'value'))})`;
}

export function readRoundTripFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [ROUND_TRIP_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  const pairs = rows.filter(({ rule }) => rule === ROUND_TRIP_RULE).map(pairOf);
  return withoutKotlinTests(projectRoot, options, pairs).map((pair) => {
    const { rule, file, line } = pair.row;
    const first = shownMember(pair.owner, pair.earlier);
    const second = shownMember(pair.owner, pair.later);
    return finding({
      rule,
      file,
      line,
      symbol: second,
      key: `${first}:${pair.later.name}`,
      message: roundTripMessage({ first, second, example: example(pair) }),
    });
  });
}
