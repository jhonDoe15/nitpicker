import type { Span, TestScanned } from '../../typed/discovery-types.mts';
import type { ArgCall, Form } from '../../typed/rule-types.mts';
import { present } from '../../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { groupOf } from '../../typed/indexing.mts';
import { trimmedEnd } from '../../discovery/text-scan.mts';
import {
  argumentCalls,
  ASSERT_ROOT,
  dotReceiver,
  isLast,
  isSizeExpression,
  receiverStart,
  reportOffset,
  resultUnused,
  squeezed,
} from './call-scan.mts';
import { assertedSubject, chainedExactly, exactlyCheckedLater } from './later/exact-checks.mts';

const NOT_EMPTY_CALL = /^(?:.+\.isNot(?:Empty|Blank)\(\)|!.+\.is(?:Empty|Blank)\(\))$/u;
const EMPTY_CALL = /^.+\.is(?:Empty|Blank)\(\)$/u;
const COMPARISON = /^(.+?)(>=|>|!=)(\d+)L?$/u;
const REVERSED = /^(\d+)L?(<=|<|!=)(.+)$/u;
const ZERO = /^0L?$/u;
const STRING_START = /^"/u;
const KOTEST_NOT_EMPTY = new Set(['shouldNotBeEmpty', 'shouldNotBeBlank']);
const SIZE_ASSERT_ROOT = /^(?:\w+\.)*assertThat\w*\s*\((.+)\)$/u;
const ASSERTJ_NOT_EMPTY = new Set(['isNotEmpty', 'isNotBlank']);
const ASSERTJ_ZERO_ARG = new Set(['isPositive', 'isNotZero']);
const SIZE_BOUNDS: Record<string, number> = {
  hasSizeGreaterThan: 0,
  hasSizeGreaterThanOrEqualTo: 1,
};
const VALUE_BOUNDS: Record<string, number> = { isGreaterThan: 0, isGreaterThanOrEqualTo: 1 };
const INFIX_BOUNDS: Record<string, string> = {
  shouldBeGreaterThan: '0',
  shouldBeGreaterThanOrEqual: '1',
  shouldHaveAtLeastSize: '1',
};
const KOTEST_INFIX =
  /(?<=[\w)\]"}!][ \t]+)(shouldNotBe|shouldBeGreaterThan|shouldBeGreaterThanOrEqual|shouldHaveAtLeastSize)[ \t]+(\w+(?:<[^<>]*>)?(?:\(\))?|"")/gu;
const EMPTY_VALUE = /^(?:empty\w*(?:<.*>)?\(\)|"")$/u;

function positiveBound(operator: string, number: string): boolean {
  return (
    (['>', '!='].includes(operator) && Number(number) === 0) ||
    (operator === '>=' && Number(number) === 1)
  );
}

function sizeComparison(argument: string): boolean {
  const text = squeezed(argument);
  const direct = COMPARISON.exec(text);
  if (direct !== null) {
    const [, subject = '', operator = '', bound = ''] = direct;
    return isSizeExpression(subject) && positiveBound(operator, bound);
  }
  const reversed = REVERSED.exec(text);
  const flipped: Record<string, string> = { '<': '>', '<=': '>=', '!=': '!=' };
  if (reversed === null) {
    return false;
  }
  const [, bound = '', operator = '', subject = ''] = reversed;
  return isSizeExpression(subject) && positiveBound(present(flipped[operator]), bound);
}

function assertionCall(call: ArgCall): boolean {
  const { name, args } = call;
  const sized: Record<string, (() => boolean) | undefined> = {
    assertTrue: () =>
      args.some((argument) => NOT_EMPTY_CALL.test(argument) || sizeComparison(argument)),
    assertFalse: () => args.some((argument) => EMPTY_CALL.test(argument)),
    assertNotEquals: () =>
      args.some((argument) => ZERO.test(squeezed(argument))) && args.some(isSizeExpression),
  };
  return Object.hasOwn(sized, name) && sized[name]?.() === true;
}

function boundOf({ args }: ArgCall): number {
  return args.length === 1 ? Number(squeezed(present(args[0])).replace(/L$/u, '')) : NaN;
}

function sizedForm(receiver: string, call: ArgCall): boolean {
  const subject = SIZE_ASSERT_ROOT.exec(receiver)?.[1];
  const sizeSubject = subject !== undefined && isSizeExpression(subject);
  const { name } = call;
  return (
    (name in SIZE_BOUNDS && boundOf(call) === SIZE_BOUNDS[name]) ||
    (sizeSubject &&
      (ASSERTJ_ZERO_ARG.has(name) ||
        (name in VALUE_BOUNDS && boundOf(call) === VALUE_BOUNDS[name])))
  );
}

function assertJ(scanned: TestScanned, call: ArgCall): boolean {
  const receiver = dotReceiver(scanned, call.offset);
  const judged =
    receiver !== undefined &&
    ASSERT_ROOT.test(receiver.text) &&
    isLast(scanned, call.close) &&
    !chainedExactly(receiver.text);
  if (!judged) {
    return false;
  }
  return (
    (ASSERTJ_NOT_EMPTY.has(call.name) && call.args.length === 0) || sizedForm(receiver.text, call)
  );
}

function kotestCall(scanned: TestScanned, call: ArgCall, body: Span): boolean {
  const receiver = dotReceiver(scanned, call.offset);
  if (receiver === undefined) {
    return false;
  }
  const listed =
    (KOTEST_NOT_EMPTY.has(call.name) && call.args.length === 0) ||
    (call.name === 'shouldHaveAtLeastSize' && call.args.map(squeezed)[0] === '1');
  return listed && resultUnused(scanned, { from: receiver.start, close: call.close, body });
}

type InfixForm = Form & { operand: string; end: number };

function boundedInfix({
  verb,
  value,
  operand,
}: {
  verb: string;
  value: string;
  operand: string;
}): boolean {
  if (INFIX_BOUNDS[verb] === value) {
    return true;
  }
  if (verb !== 'shouldNotBe') {
    return false;
  }
  return EMPTY_VALUE.test(value) || (value === '0' && isSizeExpression(operand));
}

function kotestInfix(
  scanned: TestScanned,
  { verb, value, start, end }: { verb: string; value: string; start: number; end: number },
): InfixForm | undefined {
  const left = receiverStart(scanned, start);
  const operand = scanned.code.slice(left, trimmedEnd(scanned, start)).trim();
  const sizeSubject = !verb.startsWith('shouldBeGreater') || isSizeExpression(operand);
  return operand !== '' && sizeSubject && boundedInfix({ verb, value, operand })
    ? { offset: left, form: verb, operand, end }
    : undefined;
}

function infixMatches(scanned: TestScanned, body: Span): InfixForm[] {
  return [...scanned.code.slice(body.start, body.end).matchAll(KOTEST_INFIX)].flatMap((match) => {
    const entry = kotestInfix(scanned, {
      verb: groupOf(match, 1),
      value: groupOf(match, 2),
      start: body.start + match.index,
      end: body.start + match.index + match[0].length,
    });
    return entry === undefined ? [] : [entry];
  });
}

function argumentSubject(call: ArgCall): string | undefined {
  return call.args.find(
    (argument) => !STRING_START.test(argument.trim()) && /[A-Za-z_]/u.test(argument),
  );
}

function subjectOf(scanned: TestScanned, call: ArgCall): string | undefined {
  if (assertionCall(call)) {
    return argumentSubject(call);
  }
  const receiver = dotReceiver(scanned, call.offset)?.text;
  return receiver !== undefined && assertJ(scanned, call) ? assertedSubject(receiver) : receiver;
}

function weakCall(scanned: TestScanned, call: ArgCall, body: Span): boolean {
  return assertionCall(call) || assertJ(scanned, call) || kotestCall(scanned, call, body);
}

export function nonEmptyChecks(scanned: TestScanned, body: Span): Form[] {
  const calls = argumentCalls(scanned, body).flatMap((call) => {
    const later = { start: call.close, end: body.end };
    function confirmed(): boolean {
      return exactlyCheckedLater(scanned, later, subjectOf(scanned, call));
    }
    return weakCall(scanned, call, body) && !confirmed()
      ? [{ offset: reportOffset(scanned, call.offset), form: call.name }]
      : [];
  });
  const infix = infixMatches(scanned, body).filter(
    ({ operand, end }) => !exactlyCheckedLater(scanned, { start: end, end: body.end }, operand),
  );
  return [...calls, ...infix.map(({ offset, form }) => ({ offset, form }))];
}
