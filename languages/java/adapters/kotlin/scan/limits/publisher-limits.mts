import { escapeRegExp } from '../typed/typed-scan.mts';
import { closingIndex } from '../kotlin-source.mts';
import { textOf } from '../../../../../../shared/values/readers.mts';

const BRACKET = /[(){}]/g;
const STEP = /\.\s*([A-Za-z_]\w*)\s*(?:<[^<>]*>\s*)?@/g;
const OTHER_PUBLISHER = /\.\s*timeout\s*\(\s*(?:Mono|Flux)\b/;
const EXPRESSION = String.raw`([^\n]*(?:\n[ \t]*\??\.[^\n]*)*)`;
const EXPRESSION_BODY = new RegExp(String.raw`^\s*(?::[^=\n{]*)?=\s*${EXPRESSION}`);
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
  'then',
  'thenMany',
  'thenEmpty',
  'and',
  'or',
  'as',
  'transform',
  'transformDeferred',
  'repeat',
  'retry',
]);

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
      text = `${text.slice(0, opens.pop())}@`;
    }
  }
  return text + expression.slice(cursor);
}

function stepNames(expression: string): string[] {
  return [...topLevel(expression).matchAll(STEP)].map((step) => textOf(step[1]));
}

function startsMore(names: string[]): boolean {
  return names.some((name) => STARTS_MORE.has(name));
}

function endsLimited(expression: string): boolean {
  const names = stepNames(expression);
  const limit = names.lastIndexOf('timeout');
  return limit !== -1 && !startsMore(names.slice(limit)) && !OTHER_PUBLISHER.test(expression);
}

function onlyGroup(code: string, pattern: string): string | undefined {
  const matches = [...code.matchAll(new RegExp(pattern, 'g'))];
  return matches.length === 1 ? matches[0]?.[1] : undefined;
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

function startingValue(code: string, expression: string): string | undefined {
  const [, name, call] = /^\s*([A-Za-z_]\w*)\s*(\(?)/.exec(expression) ?? [];
  if (name === undefined) {
    return undefined;
  }
  return call === '('
    ? helperBody(code, name)
    : onlyGroup(code, String.raw`\bval\s+${escapeRegExp(name)}\s*(?::[^=\n]*)?=\s*${EXPRESSION}`);
}

export function publisherIsLimited(code: string, expression: string): boolean {
  const start = startingValue(code, expression);
  return (
    endsLimited(expression) ||
    (start !== undefined && !startsMore(stepNames(expression)) && endsLimited(start))
  );
}
