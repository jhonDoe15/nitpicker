import { present } from '../../../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import type {
  ClassInfo,
  FunctionInfo,
  Span,
  TestNode,
  TestScanned,
} from '../../../typed/discovery-types.mts';
import type { Exec } from '../../../typed/report-types.mts';
import type { Construct, LoopScope } from '../../../typed/rule-types.mts';
import { groupOf } from '../../../typed/indexing.mts';
import { functionOwners, functionsOf } from '../../../discovery/functions.mts';
import { closeOf, repeatUntil, skipSpace } from '../../../discovery/text-scan.mts';
import { assertsIn } from '../assertion-calls.mts';
import { constructsIn } from '../flow-constructs.mts';
import { cannotPassSilently } from './guarded-loops.mts';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';

type HelperFn = FunctionInfo & { owner: ClassInfo | undefined };
type HelperIndex = { helpers: HelperFn[]; byName: Map<string, HelperFn[]> };
type Asserting = { asserting: Set<HelperFn>; callees: Map<HelperFn, HelperFn[]> };
const INT = String.raw`(-?\d[\d_]*)L?`;
const RANGE = String.raw`${INT}\s*(\.\.<|\.\.|until|downTo)\s*${INT}(?:\s+step\s+\d[\d_]*L?)?`;
const FOR_RANGE = new RegExp(String.raw`^\s*\w+\s+in\s+(?:\(\s*${RANGE}\s*\)|${RANGE})\s*$`, 'u');
const RANGE_RECEIVER = new RegExp(String.raw`\(\s*${RANGE}\s*\)\s*$`, 'u');
const REPEAT_COUNT = /^repeat\s*\(\s*(\d[\d_]*)\s*\)/u;
const DO = /^do\b/u;
const RECEIVER_WINDOW = 120;
const PROPERTY_CALL =
  /(?<![\w.`])(?:checkAll|forAll|forNone|forOne|forSome)(?:\s*<[^<>()]*>)?\s*(?=[({])/gu;
const ASSERT_ALL = /(?<![\w.`])assertAll\s*(?=\()/gu;
const CALL = /(?<![\w.`:])(?:this\s*\.\s*)?([A-Za-z_]\w*)\s*(?=[({])/gu;
const REFERENCE = /(?<![\w.`])(?:this\s*)?::\s*([A-Za-z_]\w*)/gu;
const FIRST_STEPS = new Map<string, (first: number, last: number) => boolean>([
  ['..', (first, last) => last >= first],
  ['..<', (first, last) => last > first],
  ['until', (first, last) => last > first],
  ['downTo', (first, last) => first >= last],
]);

function number(text: string): number {
  return Number(text.replaceAll('_', ''));
}

function nonEmpty(match: Exec): boolean {
  if (match === null) {
    return false;
  }
  const values = match.slice(1).filter((part: string | undefined) => part !== undefined);
  const [first = '', operator = '', last = ''] = values;
  const step = FIRST_STEPS.get(operator);
  return step !== undefined && step(number(first), number(last));
}

export function runsAtLeastOnce(scanned: TestScanned, construct: Construct): boolean {
  const { code } = scanned;
  const start = code.slice(construct.from, construct.from + RECEIVER_WINDOW);
  if (construct.construct !== 'loop') {
    return false;
  }
  if (DO.test(start)) {
    return true;
  }
  const repeat = REPEAT_COUNT.exec(start);
  if (repeat !== null) {
    return number(groupOf(repeat, 1)) > 0;
  }
  const { header } = construct;
  if (header !== undefined) {
    return nonEmpty(FOR_RANGE.exec(code.slice(header.start, header.end)));
  }
  const receiver = code.slice(Math.max(0, construct.from - RECEIVER_WINDOW), construct.from);
  return nonEmpty(RANGE_RECEIVER.exec(receiver));
}

function callRanges(scanned: TestScanned, body: Span, pattern: RegExp): Span[] {
  const { code } = scanned;
  return [...code.slice(body.start, body.end).matchAll(pattern)].map((match) => {
    const open = body.start + match.index + match[0].length;
    const close = closeOf(scanned, open);
    const lambda = code[open] === '(' ? skipSpace(code, close + 1) : -1;
    const end = code[lambda] === '{' ? closeOf(scanned, lambda) : close;
    return { start: body.start + match.index, end };
  });
}

export function exemptRanges(scanned: TestScanned, body: Span): Span[] {
  return [...callRanges(scanned, body, PROPERTY_CALL), ...callRanges(scanned, body, ASSERT_ALL)];
}

export function insideAny(ranges: Span[], offset: number): boolean {
  return ranges.some(({ start, end }) => offset > start && offset < end);
}

function inside(range: Span, offset: number): boolean {
  return offset >= range.start && offset < range.end;
}

function namesIn(pattern: RegExp, text: string): string[] {
  return [...text.matchAll(pattern)].map((match) => groupOf(match, 1));
}

function nestedIn(outer: ClassInfo, klass: ClassInfo | undefined): boolean {
  return klass !== undefined && outer.bodyOpen < klass.offset && klass.offset < outer.bodyClose;
}

function helperIndex(scanned: TestScanned, tests: TestNode[]): HelperIndex {
  const owners = functionOwners(scanned);
  const all = functionsOf(scanned);
  const testOffsets = new Set(tests.map(({ offset }) => offset));
  const bodies = [...tests.map(({ body }) => body), ...all.map(({ body }) => body)];
  const helpers = all
    .filter((fn) => !testOffsets.has(fn.offset))
    .filter((fn) => !bodies.some((body) => body !== fn.body && inside(body, fn.offset)))
    .map((fn) => ({ ...fn, owner: owners.get(fn.offset) }));
  return { helpers, byName: Map.groupBy(helpers, ({ name }) => name) };
}

function visible(candidates: HelperFn[], owner: ClassInfo | undefined): HelperFn[] {
  const members =
    owner === undefined
      ? []
      : candidates.filter(
          (fn) => fn.owner !== undefined && (fn.owner === owner || nestedIn(owner, fn.owner)),
        );
  const scoped = members.length > 0 ? members : candidates.filter((fn) => fn.owner === undefined);
  return scoped.length === 1 ? scoped : [];
}

function resolvedCalls(
  { scanned, index }: { scanned: TestScanned; index: HelperIndex },
  range: Span,
  owner: ClassInfo | undefined,
): HelperFn[] {
  const text = scanned.code.slice(range.start, range.end);
  const local = new Set(
    functionsOf(scanned)
      .filter((fn) => inside(range, fn.offset))
      .map(({ name }) => name),
  );
  const names = new Set([...namesIn(CALL, text), ...namesIn(REFERENCE, text)]);
  return [...names]
    .filter((name) => !local.has(name))
    .flatMap((name) => visible(index.byName.get(name) ?? [], owner));
}

function assertingHelpers(scanned: TestScanned, index: HelperIndex): Asserting {
  const { helpers } = index;
  const callees = new Map(
    helpers.map((fn) => [fn, resolvedCalls({ scanned, index }, fn.body, fn.owner)]),
  );
  const asserting = new Set(helpers.filter((fn) => assertsIn(scanned, fn.body.start, fn.body.end)));
  repeatUntil(helpers.length + 1, () => {
    const grown = helpers.filter(
      (fn) =>
        !asserting.has(fn) && present(callees.get(fn)).some((callee) => asserting.has(callee)),
    );
    for (const fn of grown) {
      asserting.add(fn);
    }
    return grown.length === 0;
  });
  return { asserting, callees };
}

function reachedHelpers(found: Asserting, start: HelperFn[]): HelperFn[] {
  const reached = new Set<HelperFn>();
  const pending = [...start];
  for (const fn of pending) {
    if (!reached.has(fn)) {
      reached.add(fn);
      appendAll(pending, present(found.callees.get(fn)));
    }
  }
  return [...reached];
}

export function outermost<T extends { from: number; to: number }>(found: T[]): T[] {
  return found.filter(
    (entry, index) =>
      !found.slice(0, index).some((outer) => outer.from <= entry.from && entry.to <= outer.to),
  );
}

function ownerOfTest(
  owners: Map<number, ClassInfo | undefined>,
  test: TestNode,
): ClassInfo | undefined {
  return test.framework === 'junit' ? owners.get(test.offset) : test.suite.klass;
}

function helperName(fn: HelperFn): string {
  return fn.owner === undefined ? fn.name : `${fn.owner.name}.${fn.name}`;
}

function loopsIn(
  scanned: TestScanned,
  fn: HelperFn,
  callsAsserting: (range: Span, owner: ClassInfo | undefined) => boolean,
): Construct[] {
  const exempt = exemptRanges(scanned, fn.body);
  const all = constructsIn(scanned, fn.body);
  const loops = all.filter(
    (entry) =>
      entry.construct === 'loop' &&
      entry.to <= fn.body.end + 1 &&
      !insideAny(exempt, entry.from) &&
      !runsAtLeastOnce(scanned, entry) &&
      !cannotPassSilently(scanned, { construct: entry, body: fn.body, all }) &&
      entry.scans.some(
        (range) => assertsIn(scanned, range.start, range.end) || callsAsserting(range, fn.owner),
      ),
  );
  return outermost(loops.toSorted((left, right) => left.from - right.from));
}

export function loopScope(scanned: TestScanned, tests: TestNode[]): LoopScope {
  const index = helperIndex(scanned, tests);
  const found = assertingHelpers(scanned, index);
  const owners = functionOwners(scanned);
  const reported = new Set<number>();
  function callsAsserting(range: Span, owner: ClassInfo | undefined): boolean {
    return resolvedCalls({ scanned, index }, range, owner).some((fn) => found.asserting.has(fn));
  }
  function helperLoops(test: TestNode): (Construct & { helper: string })[] {
    const owner = ownerOfTest(owners, test);
    const entries = reachedHelpers(
      found,
      resolvedCalls({ scanned, index }, test.body, owner),
    ).flatMap((fn) =>
      loopsIn(scanned, fn, callsAsserting).map((loop) => ({ ...loop, helper: helperName(fn) })),
    );
    const fresh = entries.filter((loop) => !reported.has(loop.from));
    for (const loop of fresh) {
      reported.add(loop.from);
    }
    return fresh;
  }
  return {
    callsAsserting: (range: Span, test: TestNode) =>
      callsAsserting(range, ownerOfTest(owners, test)),
    helperLoops,
  };
}
