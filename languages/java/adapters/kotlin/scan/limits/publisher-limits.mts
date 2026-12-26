import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { closingIndex } from '../kotlin-source.mts';
import { textOf } from '../../../../../../shared/values/readers.mts';

const BRACKET = /[(){}]/g;
const STEP = /\.\s*([A-Za-z_]\w*)\s*(?:<[^<>]*>\s*)?([@#])/g;
const OTHER_PUBLISHER = /\.\s*timeout\s*\(\s*(?:Mono|Flux)\b/;
const EXPRESSION = String.raw`([^\n]*(?:\n[ \t]*\??\.[^\n]*)*)`;
const EXPRESSION_BODY = new RegExp(String.raw`^\s*(?::[^=\n{]*)?=\s*${EXPRESSION}`);
const VALUE = new RegExp(String.raw`^val\s+\w+\s*(?::[^=\n]*)?=\s*${EXPRESSION}`);
const STARTS_MORE = new Set([
  'flatMap',
  'flatMapMany',
  'flatMapSequential',
  'flatMapDelayError',
  'concatMap',
  'concatMapDelayError',
  'switchMap',
  'zipWith',
  'zipWhen',
  'mergeWith',
  'concatWith',
  'startWith',
  'delayElement',
  'delayElements',
  'delaySequence',
  'delaySubscription',
  'delayUntil',
  'expand',
  'expandDeep',
  'thenMany',
  'thenEmpty',
  'and',
  'as',
  'transform',
  'transformDeferred',
]);

const STARTS_MORE_WITH_ARGUMENTS = new Set(['then', 'or']);
const STARTS_MORE_WITHOUT_ARGUMENTS = new Set(['repeat', 'retry']);

type Step = { name: string; bare: boolean };

function topLevel(expression: string): string {
  const opens: number[] = [];
  let text = '';
  let cursor = 0;
  for (const { index, 0: bracket } of expression.matchAll(BRACKET)) {
    text += expression.slice(cursor, index);
    cursor = index + 1;
    if (bracket === '(' || bracket === '{') {
      opens.push(text.length);
      text += bracket;
    } else {
      const open = opens.pop() ?? 0;
      text = `${text.slice(0, open)}${text.slice(open + 1).trim() === '' ? '#' : '@'}`;
    }
  }
  return text + expression.slice(cursor);
}

function stepsOf(expression: string): Step[] {
  return [...topLevel(expression).matchAll(STEP)].map((step) => ({
    name: textOf(step[1]),
    bare: step[2] === '#',
  }));
}

function startsMore(steps: Step[]): boolean {
  return steps.some(
    ({ name, bare }) =>
      STARTS_MORE.has(name) ||
      (bare ? STARTS_MORE_WITHOUT_ARGUMENTS : STARTS_MORE_WITH_ARGUMENTS).has(name),
  );
}

function endsLimited(expression: string): boolean {
  const steps = stepsOf(expression);
  const limit = steps.findLastIndex(({ name }) => name === 'timeout');
  return limit !== -1 && !startsMore(steps.slice(limit)) && !OTHER_PUBLISHER.test(expression);
}

function latestValue(code: string, name: string): string | undefined {
  const own = String.raw`(?<![\w$.])${escapeRegExp(name)}\s*(?::(?!:)|=(?!=))`;
  const declared = [...code.matchAll(new RegExp(String.raw`(?:\bval\s+)?${own}`, 'g'))].at(-1);
  return declared?.[0].startsWith('val') === true
    ? VALUE.exec(code.slice(declared.index))?.[1]
    : undefined;
}

function helperBody(code: string, name: string): string | undefined {
  const heads = [...code.matchAll(new RegExp(String.raw`\bfun\s+${escapeRegExp(name)}\s*\(`, 'g'))];
  const [head] = heads;
  if (head === undefined || heads.length > 1) {
    return undefined;
  }
  const close = closingIndex(code, head.index + head[0].length - 1);
  return EXPRESSION_BODY.exec(code.slice(close + 1))?.[1];
}

function startingValue(code: string, expression: string, end: number): string | undefined {
  const [, name, call] = /^\s*([A-Za-z_]\w*)\s*(\(?)/.exec(expression) ?? [];
  if (name === undefined) {
    return undefined;
  }
  return call === '(' ? helperBody(code, name) : latestValue(code.slice(0, end), name);
}

export function publisherIsLimited(code: string, expression: string, end: number): boolean {
  const start = startingValue(code, expression, end);
  return (
    endsLimited(expression) ||
    (start !== undefined && !startsMore(stepsOf(expression)) && endsLimited(start))
  );
}
