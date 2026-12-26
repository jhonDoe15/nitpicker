import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { closingIndex, enclosingOpen, openBrackets } from '../kotlin-source.mts';
import { matchesFrom } from '../kotlin-brackets.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type Step = { name: string; bare: boolean };
type Answer = { start: number; after: number };

const LONGEST_DECLARATION = 200;
const KEPT_IN = /\bva[lr]\s+([A-Za-z_]\w*)\s*(?::[^=\n]*)?=\s*(?:[\w.]*\.\s*)?$/;
const SENDS = /\.\s*sendAsync\s*$/;
const STEP = /\s*\??\.\s*([A-Za-z_]\w*)\s*(?:<[^<>()]*>\s*)?(?=[({])/y;
const LAMBDA = /\s*(?=\{)/y;
const GIVEN_BACK = /(?:\breturn\s|\)\s*(?::[^=(){}]*)?=)[\w.\s]*$/;
const DEADLINE_BLOCK = /\bwithTimeout(?:OrNull)?\s*\([^{}]*$/;
const LIMITS = new Set(['orTimeout', 'completeOnTimeout']);
const LOGS = /\blog(?:ger)?\s*\.\s*\w+\s*$/i;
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

function untilTheWait(steps: Step[]): Step[] {
  const wait = steps.findIndex(({ name }) => WAITS.has(name));
  return wait === -1 ? steps : steps.slice(0, wait + 1);
}

function stepsLimit(code: string, start: number, after: number): boolean {
  const steps = untilTheWait(stepsAfter(code, after));
  const wait = steps.find(({ name }) => WAITS.has(name));
  if (steps.some(({ name }) => LIMITS.has(name)) || (wait?.name === 'get' && !wait.bare)) {
    return true;
  }
  if (wait === undefined) {
    return GIVEN_BACK.test(before(code, start));
  }
  return (
    wait.name === 'await' &&
    openBrackets(code, start).some((open) => DEADLINE_BLOCK.test(before(code, open)))
  );
}

function keptAnswers(code: string, { start, after }: Answer): Answer[] {
  const kept = KEPT_IN.exec(`${before(code, start)}.`)?.[1];
  return kept === undefined || stepsAfter(code, after).some(({ name }) => WAITS.has(name))
    ? []
    : usesAfter(code, kept, after).map((use) => ({ start: use, after: use + kept.length }));
}

function answerIsLimited(code: string, open: number): boolean {
  const sent = {
    start: open - present(SENDS.exec(code.slice(0, open)))[0].length,
    after: closingIndex(code, open) + 1,
  };
  const kept = keptAnswers(code, sent);
  const later = kept.flatMap((answer) => keptAnswers(code, answer));
  return [sent, ...kept, ...later].some(({ start, after }) => stepsLimit(code, start, after));
}

function sendingOpen(code: string, argument: number): number | undefined {
  const open = enclosingOpen(code, argument, '(');
  const first = open !== -1 && /^[\s\w.]*$/.test(code.slice(open + 1, argument));
  return first && SENDS.test(before(code, open)) ? open : undefined;
}

function onlyRead(code: string, use: number, name: string): boolean {
  const open = enclosingOpen(code, use, '(');
  return (
    /^\s*\??\.\s*\w/.test(code.slice(use + name.length)) ||
    (open !== -1 && LOGS.test(before(code, open)))
  );
}

export function onlyLimitedAnswers(code: string, request: number): boolean {
  const kept = KEPT_IN.exec(before(code, request))?.[1];
  const places =
    kept === undefined
      ? [request]
      : usesAfter(code, kept, request).filter((use) => !onlyRead(code, use, kept));
  return (
    places.length > 0 &&
    places.every((place) => {
      const open = sendingOpen(code, place);
      return open !== undefined && answerIsLimited(code, open);
    })
  );
}
