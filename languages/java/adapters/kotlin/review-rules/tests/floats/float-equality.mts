import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { FLOAT_EQUALITY_RULE } from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import type { Span, Suite, TestScanned } from '../typed/discovery-types.mts';
import type { Report } from '../typed/report-types.mts';
import { groupOf } from '../typed/indexing.mts';
import type { FloatHit, NamedArg } from '../typed/rule-types.mts';
import { splitArguments } from '../../../scan/kotlin-source.mts';
import { classesOf } from '../discovery/declarations.mts';
import { functionOwners, functionsOf } from '../discovery/functions.mts';
import { testBodies } from '../discovery/test-units.mts';
import { HOLDER, isFractional, NUMBER } from './fractional-literal.mts';
import { usesComparator } from './call-chain.mts';
import { truthHits } from './truth-assertions.mts';

const FLOAT_EQUALITY_MESSAGE =
  'Do not assert exact equality with a fractional floating-point literal: a computed 0.1 + 0.2 differs from 0.3 in the last bits, so the test fails on rounding noise or passes by luck. The same holds for assertTrue(x == 0.1) and for a != check. Give the comparison a tolerance: assertEquals(expected, actual, absoluteTolerance = 1e-9) in kotlin.test, the delta overload in JUnit, `actual shouldBe (expected plusOrMinus 1e-9)` in Kotest, or assertThat(actual).isCloseTo(expected, within(1e-9)) in AssertJ. An integral literal such as 1.0 is exact and allowed.';

const EQUALS_CALL = new RegExp(
  String.raw`(?<![\w.\x60])(?:${HOLDER})?(assertEquals|assertNotEquals)\s*(?:<[^<>()]*>\s*)?\(`,
  'gu',
);
const SHOULD_CALL = /(?<=\.)(shouldBe|shouldNotBe)\s*\(/gu;
const ASSERTJ_CALL = /(?<=\.)(isEqualTo|isNotEqualTo)\s*\(/gu;
const LITERAL_OPERAND = String.raw`(?:[-+]?${NUMBER}|\([-+]?${NUMBER}\))`;
const CONTINUATION = String.raw`[ \t]*(?:\.|\?\.|\?:|&&|\|\|)`;
const SHOULD_INFIX = new RegExp(
  String.raw`(?<=[\w)\]"}][ \t]{1,16})(shouldBe|shouldNotBe)[ \t]+(${LITERAL_OPERAND})` +
    String.raw`(?=[ \t]*(?:[)};,]|\r?\n(?!${CONTINUATION})|$))`,
  'gu',
);
const ASSERTJ_IMPORT = /\borg\.assertj\b/u;
const NAMED_ARGUMENT = /^(\w+)\s*=(?!=)([\s\S]*)$/u;
const TOLERANCE_NAMES = new Set(['absoluteTolerance', 'delta']);
const VALUE_NAMES = new Set(['expected', 'actual']);
const MESSAGE_START = /^["{]/u;
const VALUE_COUNT = 2;
const MESSAGE_FIRST_COUNT = 3;

function argumentsOf(scanned: TestScanned, open: number): NamedArg[] {
  const { parts } = splitArguments(scanned.code, open);
  return parts.map(({ start, end }) => {
    const text = scanned.code.slice(start, end).trim();
    const named = NAMED_ARGUMENT.exec(text);
    return named === null ? { text } : { name: groupOf(named, 1), text: groupOf(named, 2).trim() };
  });
}

function isExactComparison(args: NamedArg[]): boolean {
  if (args.some(({ name }) => name !== undefined && TOLERANCE_NAMES.has(name))) {
    return false;
  }
  const positional = args.filter(({ name }) => name === undefined);
  const leading =
    positional.length >= MESSAGE_FIRST_COUNT && MESSAGE_START.test(present(positional[0]).text)
      ? 1
      : 0;
  const values = [
    ...positional.slice(leading, leading + VALUE_COUNT),
    ...args.filter(({ name }) => name !== undefined && VALUE_NAMES.has(name)),
  ];
  const third = positional[leading + VALUE_COUNT];
  const hasDelta = third !== undefined && !MESSAGE_START.test(third.text);
  return !hasDelta && values.some(({ text }) => isFractional(text));
}

function callHits(
  scanned: TestScanned,
  pattern: RegExp,
  isExact: (args: NamedArg[], match: RegExpExecArray) => boolean,
): FloatHit[] {
  return [...scanned.code.matchAll(pattern)].flatMap((match) => {
    const open = match.index + match[0].length - 1;
    return isExact(argumentsOf(scanned, open), match)
      ? [{ name: groupOf(match, 1), offset: match.index + match[0].indexOf(groupOf(match, 1)) }]
      : [];
  });
}

function isSingleFraction(args: NamedArg[]): boolean {
  return args.length === 1 && isFractional(present(args[0]).text);
}

function infixHits(scanned: TestScanned): FloatHit[] {
  return [...scanned.code.matchAll(SHOULD_INFIX)]
    .filter((match) => isFractional(groupOf(match, 2)))
    .map((match) => ({ name: groupOf(match, 1), offset: match.index }));
}

function hitsIn(scanned: TestScanned): FloatHit[] {
  const assertj = ASSERTJ_IMPORT.test(scanned.code);
  function plainAssertion(args: NamedArg[], match: RegExpExecArray): boolean {
    return isSingleFraction(args) && !usesComparator(scanned, match.index - 1);
  }
  return [
    ...callHits(scanned, EQUALS_CALL, isExactComparison),
    ...callHits(scanned, SHOULD_CALL, isSingleFraction),
    ...(assertj ? callHits(scanned, ASSERTJ_CALL, plainAssertion) : []),
    ...infixHits(scanned),
    ...truthHits(scanned, { assertj }),
  ];
}

function contains(range: Span, offset: number): boolean {
  return range.start <= offset && offset < range.end;
}

function innermost<T extends { range: Span }>(candidates: T[], offset: number): T | undefined {
  return candidates
    .filter(({ range }) => contains(range, offset))
    .reduce<T | undefined>(
      (best, candidate) =>
        best === undefined || candidate.range.start > best.range.start ? candidate : best,
      undefined,
    );
}

function symbolFinder(scanned: TestScanned, suites: Suite[]): (offset: number) => string {
  const nodes = testBodies(scanned, suites).map((node) => ({
    range: node.body,
    symbol: node.symbol,
  }));
  const owners = functionOwners(scanned);
  const functions = functionsOf(scanned).map((fn) => ({
    range: fn.body,
    symbol: [owners.get(fn.offset)?.name, fn.name]
      .filter((name) => name !== undefined && name !== '')
      .join('.'),
  }));
  const classes = classesOf(scanned).map((klass) => ({
    range: { start: klass.offset, end: klass.end },
    symbol: klass.name,
  }));
  return (offset) =>
    (innermost(nodes, offset) ?? innermost(functions, offset) ?? innermost(classes, offset))
      ?.symbol ?? '';
}

export function floatEqualityReports(scanned: TestScanned, suites: Suite[]): Report[] {
  const symbolAt = symbolFinder(scanned, suites);
  return hitsIn(scanned).map(({ name, offset }) => {
    const symbol = symbolAt(offset);
    return {
      rule: FLOAT_EQUALITY_RULE,
      offset,
      symbol,
      key: `${symbol}:${name}`,
      message: FLOAT_EQUALITY_MESSAGE,
    };
  });
}
