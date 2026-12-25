import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';
import { textAt } from '../../../reuse/source/jvm-members.mts';
import { forward, startsNewLine } from '../../max-value-sums/source/source-file.mts';
import { topLevelIndexes } from '../../max-value-sums/source/walk.mts';
import { openerAt, partnerAt } from '../../max-value-sums/source/positions.mts';
import { isSettledPast, splitAt, type Claim } from './counts.mts';
import type { Frame, SourceFile, Span } from '../../max-value-sums/sum-types.mts';

type Branch = { readonly test: Span; readonly then: Span; readonly otherwise: Span | undefined };

const HEADED = new Set(['if', 'for', 'while']);
const STATEMENT_ENDS = new Set([';', '{', '}']);
const LABEL_LENGTH = 2;
const LEAVING = new Set(['return', 'throw', 'continue', 'break']);
const CASES = new Set(['case', 'default', '->']);
const STARTS_EXPRESSION = new Set([';', '=', ',', 'return', '->', 'else', '{']);
const GOES_ON = new Set(['&&', '||', '?:', '.', '?.']);

function startsKotlinLine(source: SourceFile, index: number): boolean {
  const { tokens, kotlin } = source;
  return kotlin && startsNewLine(tokens, index) && !GOES_ON.has(textAt(tokens, index));
}

function simpleEnd(source: SourceFile, from: number, to: number): number {
  for (const index of topLevelIndexes(source, { from, to })) {
    const text = textAt(source.tokens, index);
    if (text === ';') {
      return index + 1;
    }
    if (index > from && (text === 'else' || startsKotlinLine(source, index))) {
      return index;
    }
  }
  return to;
}

function statementEnd(source: SourceFile, from: number, to: number): number {
  const steps = [{ at: from, open: 0 }];
  for (const { at, open } of steps) {
    if (at >= to) {
      return to;
    }
    const text = textAt(source.tokens, at);
    if (HEADED.has(text) && textAt(source.tokens, at + 1) === '(') {
      steps.push({ at: partnerAt(source, at + 1) + 1, open: open + (text === 'if' ? 1 : 0) });
      continue;
    }
    const end = text === '{' ? partnerAt(source, at) + 1 : simpleEnd(source, at, to);
    if (open === 0 || textAt(source.tokens, end) !== 'else') {
      return end;
    }
    steps.push({ at: end + 1, open: open - 1 });
  }
  return to;
}

function branchAt(source: SourceFile, index: number, { to }: Span): Branch | undefined {
  const open = index + 1;
  if (textAt(source.tokens, index) !== 'if' || textAt(source.tokens, open) !== '(') {
    return undefined;
  }
  const close = partnerAt(source, open);
  const then = { from: close + 1, to: statementEnd(source, close + 1, to) };
  const otherwise =
    textAt(source.tokens, then.to) === 'else'
      ? { from: then.to + 1, to: statementEnd(source, then.to + 1, to) }
      : undefined;
  return { test: { from: open + 1, to: close }, then, otherwise };
}

function holds({ from, to }: Span, index: number): boolean {
  return index >= from && index < to;
}

function lastStatement(source: SourceFile, { from, to }: Span): number {
  if (textAt(source.tokens, from) !== '{') {
    return from;
  }
  const end = partnerAt(source, from);
  const starts = [from + 1];
  for (const place of starts) {
    const next = statementEnd(source, place, end);
    if (next < end) {
      starts.push(next);
    }
  }
  const start = lastOf(starts, from);
  return start < to ? start : from;
}

function isOneOfAnother(source: SourceFile, index: number): boolean {
  const before = textAt(source.tokens, index - 1);
  const header = textAt(source.tokens, partnerAt(source, index - 1) - 1);
  const isLabelled =
    before === ':' && STATEMENT_ENDS.has(textAt(source.tokens, index - LABEL_LENGTH - 1));
  return (
    before === 'else' || before === 'do' || isLabelled || (before === ')' && HEADED.has(header))
  );
}

function leavesFor(source: SourceFile, { then, otherwise }: Branch, call: number): boolean {
  const end = otherwise?.to ?? then.to;
  const between = source.tokens.slice(end, call);
  return (
    end <= call &&
    LEAVING.has(textAt(source.tokens, lastStatement(source, then))) &&
    !between.some(
      ({ text }, offset) =>
        CASES.has(text) && openerAt(source, end + offset) === openerAt(source, then.from),
    )
  );
}

function isAround(source: SourceFile, opener: number, call: number): boolean {
  return opener < call && partnerAt(source, opener) > call;
}

function branchClaims(source: SourceFile, frame: Frame, call: number): Claim[] {
  return source.tokens.slice(frame.body.from, call).flatMap((_, offset): Claim[] => {
    const index = frame.body.from + offset;
    const opener = openerAt(source, index);
    const isOutside = opener < frame.body.from;
    const span = { from: index, to: isOutside ? frame.body.to : partnerAt(source, opener) };
    const isNear = isOutside || isAround(source, opener, call);
    const branch = isNear ? branchAt(source, index, span) : undefined;
    if (branch === undefined) {
      return [];
    }
    if (holds(branch.then, call)) {
      return [{ test: branch.test, holds: false }];
    }
    const isPast =
      (branch.otherwise !== undefined && holds(branch.otherwise, call)) ||
      (!isOneOfAnother(source, index) && leavesFor(source, branch, call));
    return isPast ? [{ test: branch.test, holds: true }] : [];
  });
}

function questionsIn(source: SourceFile, span: Span): { asked: number[]; closed: Span[] } {
  const asked: number[] = [];
  const closed: Span[] = [];
  for (const index of source.kotlin ? [] : topLevelIndexes(source, span)) {
    const text = textAt(source.tokens, index);
    const question = text === ':' ? asked.pop() : undefined;
    if (text === '?') {
      asked.push(index);
    } else if (question !== undefined && asked.length === 0) {
      closed.push({ from: question, to: index });
    }
  }
  return { asked, closed };
}

function ternaryClaims(source: SourceFile, span: Span): { claims: Claim[]; rest: Span } {
  const { asked, closed } = questionsIn(source, span);
  const refused = closed.map(({ from: question }, index) => ({
    test: { from: (closed[index - 1]?.to ?? span.from - 1) + 1, to: question },
    holds: true,
  }));
  const open = (closed.at(-1)?.to ?? span.from - 1) + 1;
  const taken = asked.map((question, index) => ({
    test: { from: (asked[index - 1] ?? open - 1) + 1, to: question },
    holds: false,
  }));
  const rest = { from: (asked.at(-1) ?? open - 1) + 1, to: span.to };
  return { claims: [...refused, ...taken], rest };
}

function expressionClaims(source: SourceFile, start: number, place: number): Claim[] {
  let from = start;
  for (const { index, end } of forward(source, start)) {
    if (index > place) {
      break;
    }
    if (index < place && STARTS_EXPRESSION.has(textAt(source.tokens, index))) {
      from = end;
    } else if (startsKotlinLine(source, index)) {
      from = index;
    }
  }
  const whole = { from, to: place };
  const { claims, rest } = ternaryClaims(source, whole);
  const either = splitAt(source, rest, '||');
  const both = splitAt(source, either.at(-1) ?? rest, '&&');
  return [
    ...claims,
    ...either.slice(0, -1).map((test) => ({ test, holds: true })),
    ...both.slice(0, -1).map((test) => ({ test, holds: false })),
  ];
}

function operandClaims(source: SourceFile, frame: Frame, call: number): Claim[] {
  const claims: Claim[] = [];
  const places = [call];
  for (const place of places) {
    if (place < frame.body.from) {
      break;
    }
    const opener = openerAt(source, place);
    const start = Math.max(opener + 1, frame.body.from);
    appendAll(claims, expressionClaims(source, start, place));
    places.push(opener);
  }
  return claims;
}

export function stopsAtLimit(
  source: SourceFile,
  { frame, call }: { readonly frame: Frame; readonly call: number },
  counter: string,
): boolean {
  return [...branchClaims(source, frame, call), ...operandClaims(source, frame, call)].some(
    (claim) => isSettledPast(source, claim, counter),
  );
}
