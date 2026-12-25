import { escapeRegExp } from '../typed/typed-scan.mts';
import { closingIndex, enclosingOpen, openBrackets } from '../kotlin-source.mts';
import { matchesFrom } from '../kotlin-brackets.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type Step = { name: string; bare: boolean };

const LONGEST_DECLARATION = 200;
const KEPT_IN = /\bva[lr]\s+([A-Za-z_]\w*)\s*(?::[^=\n]*)?=\s*(?:[\w.]+\s*\.\s*)?$/;
const SENDS = /\.\s*sendAsync\s*$/;
const STEP = /\s*\??\.\s*([A-Za-z_]\w*)\s*(?:<[^<>()]*>\s*)?(?=[({])/y;
const LAMBDA = /\s*(?=\{)/y;
const GIVEN_BACK = /(?:\breturn\s|\)\s*(?::[^=(){}]*)?=)[\w.\s]*$/;
const DEADLINE_BLOCK = /\bwithTimeout(?:OrNull)?\s*\([^{}]*$/;
const LIMITS = new Set(['orTimeout', 'completeOnTimeout']);
const WAITS = new Set(['get', 'join', 'await']);

function stepsAfter(code: string, from: number): Step[] {
  const steps: Step[] = [];
  const starts = [from];
  for (const start of starts) {
    STEP.lastIndex = start;
    const step = STEP.exec(code);
    if (step !== null) {
      const open = STEP.lastIndex;
      const close = closingIndex(code, open);
      steps.push({ name: present(step[1]), bare: code.slice(open + 1, close).trim() === '' });
      LAMBDA.lastIndex = close + 1;
      const lambda = code.charAt(open) === '(' && LAMBDA.test(code);
      starts.push((lambda ? closingIndex(code, LAMBDA.lastIndex) : close) + 1);
    }
  }
  return steps;
}

function before(code: string, offset: number): string {
  return code.slice(Math.max(0, offset - LONGEST_DECLARATION), offset);
}

function usesAfter(code: string, name: string, offset: number): number[] {
  const block = enclosingOpen(code, offset);
  const end = block === -1 ? code.length : closingIndex(code, block);
  const pattern = new RegExp(String.raw`(?<![\w$.])${escapeRegExp(name)}(?![\w$])`);
  return [...matchesFrom(code.slice(0, end), pattern, offset)].map(({ index }) => index);
}

function stepsLimit(code: string, start: number, after: number): boolean {
  const steps = stepsAfter(code, after);
  if (steps.some(({ name, bare }) => LIMITS.has(name) || (name === 'get' && !bare))) {
    return true;
  }
  if (!steps.some(({ name }) => WAITS.has(name))) {
    return GIVEN_BACK.test(before(code, start));
  }
  return (
    steps.some(({ name }) => name === 'await') &&
    openBrackets(code, start).some((open) => DEADLINE_BLOCK.test(before(code, open)))
  );
}

function answerIsLimited(code: string, open: number): boolean {
  const after = closingIndex(code, open) + 1;
  const start = open - present(SENDS.exec(code.slice(0, open)))[0].length;
  const kept = KEPT_IN.exec(`${before(code, start)}.`)?.[1];
  return (
    stepsLimit(code, start, after) ||
    (kept !== undefined &&
      stepsAfter(code, after).length === 0 &&
      usesAfter(code, kept, after).some((use) => stepsLimit(code, use, use + kept.length)))
  );
}

function sendingOpen(code: string, argument: number): number | undefined {
  const open = enclosingOpen(code, argument, '(');
  const first = open !== -1 && /^[\s\w.]*$/.test(code.slice(open + 1, argument));
  return first && SENDS.test(before(code, open)) ? open : undefined;
}

export function onlyLimitedAnswers(code: string, request: number): boolean {
  const kept = KEPT_IN.exec(before(code, request))?.[1];
  const places = kept === undefined ? [request] : usesAfter(code, kept, request);
  return (
    places.length > 0 &&
    places.every((place) => {
      const open = sendingOpen(code, place);
      return open !== undefined && answerIsLimited(code, open);
    })
  );
}
