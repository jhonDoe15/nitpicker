import { present } from '../../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import type { Span, TestNode, TestScanned } from '../../typed/discovery-types.mts';
import type { Construct, FlowHit, LoopScope, RangeScope } from '../../typed/rule-types.mts';
import { assertsIn, endsBranch } from './assertion-calls.mts';
import { constructsIn } from './flow-constructs.mts';
import { cannotPassSilently } from './loops/guarded-loops.mts';
import { exemptRanges, insideAny, outermost, runsAtLeastOnce } from './loops/loop-scope.mts';

export const CONTROL_FLOW_MESSAGE =
  'Assert unconditionally. An assertion inside an if, a when, a loop, a safe call, a try/catch that swallows the failure or a runCatching can be skipped, so the test passes without checking anything: a loop over an empty list, or a branch the data never takes, checks nothing. A branch or loop that calls a same-file helper which asserts is checked like one that asserts, and a loop in such a helper too; a loop that cannot run zero times (repeat(3), for (i in 1..3), do/while) is fine. Assert in every branch (an if/else or when whose branches all assert or fail is fine), or narrow with assertNotNull, assertIs or `?: fail(...)` instead of an if or a safe call. Put a table of cases in a parameterized test (@ParameterizedTest with @MethodSource or @CsvSource, Kotest withData) and assert every time; for a loop over results, assert the whole collection at once (assertEquals(expected, results), shouldContainExactly, AssertJ containsExactly). Do not return early before the assertions, and let assertion errors escape. An exception fits only a case that cannot be stated unconditionally, such as cases generated at run time.';

const PROPERTY_ANNOTATIONS = new Set(['Property', 'Example']);
const RETURN = /(?<![\w.])return\b/u;

function assertive(scanned: TestScanned, construct: Construct, scope: RangeScope): boolean {
  return construct.scans.some(
    (range) => assertsIn(scanned, range.start, range.end) || scope.callsAsserting(range),
  );
}

function everyBranchEnds(scanned: TestScanned, construct: Construct, scope: RangeScope): boolean {
  const { branches = [], exhaustive = false } = construct;
  return (
    exhaustive &&
    branches.every(
      (range) => endsBranch(scanned, range.start, range.end) || scope.callsAsserting(range),
    )
  );
}

function flagged(scanned: TestScanned, construct: Construct, scope: RangeScope): boolean {
  return assertive(scanned, construct, scope) && !everyBranchEnds(scanned, construct, scope);
}

function earlyReturns(scanned: TestScanned, body: Span, constructs: Construct[]): Construct[] {
  return constructs
    .filter(
      (entry) =>
        entry.construct === 'if' &&
        !entry.scans.some((range) => assertsIn(scanned, range.start, range.end)),
    )
    .filter((entry) =>
      present(entry.branches).some(({ start, end }) => RETURN.test(scanned.code.slice(start, end))),
    )
    .filter((entry) => assertsIn(scanned, entry.to, body.end))
    .map((entry) => ({ ...entry, construct: 'early-return' }));
}

export function assertionsInControlFlow(
  scanned: TestScanned,
  node: TestNode,
  fileScope: LoopScope,
): FlowHit[] {
  const { body } = node;
  const scope: RangeScope = { callsAsserting: (range) => fileScope.callsAsserting(range, node) };
  if (node.annotations.some(({ name }) => PROPERTY_ANNOTATIONS.has(name))) {
    return [];
  }
  const all = constructsIn(scanned, body).filter((entry) => entry.to <= body.end + 1);
  const headers = all.flatMap(({ header }) => (header === undefined ? [] : [header]));
  const operators = new Set(['logical', 'elvis']);
  const exempt = exemptRanges(scanned, body);
  const kept = all.filter(
    (entry) =>
      !(
        insideAny(exempt, entry.from) ||
        runsAtLeastOnce(scanned, entry) ||
        cannotPassSilently(scanned, { construct: entry, body, all }) ||
        (operators.has(entry.construct) && insideAny(headers, entry.from))
      ),
  );
  const found = [
    ...kept.filter((entry) => flagged(scanned, entry, scope)),
    ...earlyReturns(scanned, body, kept),
  ].toSorted((left, right) => left.from - right.from || right.to - left.to);
  return outermost(found).map(({ construct, from, to }) => ({ construct, from, to }));
}
