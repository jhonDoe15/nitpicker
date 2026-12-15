import type { OutlineType } from '../../../messages/java-members.mts';
import { closing } from '../source-facts/java-model.mts';

/**
 * The code of a file that may run later, on another thread, than the member that holds it: the
 * bodies of lambdas. Anonymous and local classes are found from the outline instead. The startup
 * fact never counts this code as startup code, since a start hook may hand it to an executor.
 */
export type Span = readonly [number, number];

const ARROW = /->/gu;
const WORD_CHARACTER = /[\w$]/u;
const DEPTH: Readonly<Record<string, number>> = {
  '(': 1,
  '[': 1,
  '{': 1,
  ')': -1,
  ']': -1,
  '}': -1,
};
const CLOSERS = new Set([')', ']']);
const OPENERS = new Set(['(', '[']);
const STATEMENT_ENDS = new Set([';', '{', '}']);
const LABELS = new Set(['case', 'default']);

function isAssignment(clean: string, at: number): boolean {
  return !'=!<>+-*/%&|^'.includes(clean.charAt(at - 1)) && clean.charAt(at + 1) !== '=';
}

function isLoneColon(clean: string, at: number): boolean {
  return clean.charAt(at - 1) !== ':' && clean.charAt(at + 1) !== ':';
}

/** Whether a character outside brackets ends the part of a statement a switch label can be. */
function endsLabel(clean: string, at: number): boolean {
  const character = clean.charAt(at);
  return (
    STATEMENT_ENDS.has(character) ||
    (character === '>' && clean.charAt(at - 1) === '-') ||
    (character === ':' && isLoneColon(clean, at)) ||
    (character === '=' && isAssignment(clean, at))
  );
}

/**
 * Whether the arrow at an offset ends a switch label rather than starting a lambda. A label is a
 * `case` or `default` keyword followed by patterns, constants and a guard, so walking back from
 * the arrow outside brackets meets the keyword before any statement end, assignment, colon or
 * other arrow. An arrow inside brackets is a lambda passed as an argument. A label this walk cannot
 * read counts as a lambda, which keeps its code out of startup code.
 */
function isSwitchRule(clean: string, arrow: number): boolean {
  let depth = 0;
  let at = arrow - 1;
  while (at >= 0) {
    const character = clean.charAt(at);
    if (CLOSERS.has(character)) {
      depth += 1;
    } else if (OPENERS.has(character)) {
      if (depth === 0) {
        return false;
      }
      depth -= 1;
    } else if (depth === 0 && endsLabel(clean, at)) {
      return false;
    } else if (depth === 0 && WORD_CHARACTER.test(character)) {
      const end = at + 1;
      while (at > 0 && WORD_CHARACTER.test(clean.charAt(at - 1))) {
        at -= 1;
      }
      if (LABELS.has(clean.slice(at, end))) {
        return true;
      }
    }
    at -= 1;
  }
  return false;
}

/** Where the body of the lambda whose arrow ends at an offset ends. */
function lambdaEnd(clean: string, from: number): number {
  const start = clean.slice(from).search(/\S/u) + from;
  if (clean[start] === '{') {
    return closing(clean, start);
  }
  let depth = 0;
  let at = start;
  for (; at < clean.length; at += 1) {
    const character = clean.charAt(at);
    depth += DEPTH[character] ?? 0;
    if (depth < 0 || (depth === 0 && (character === ',' || character === ';'))) {
      break;
    }
  }
  return at;
}

export function lambdasOf(clean: string): Span[] {
  return [...clean.matchAll(ARROW)]
    .filter((match) => !isSwitchRule(clean, match.index))
    .map((match) => [match.index, lambdaEnd(clean, match.index + 2)] as const);
}

function inside(type: OutlineType, offset: number): boolean {
  return Number(type.start) <= offset && offset <= Number(type.end);
}

/**
 * The innermost declared type holding an offset, or `undefined` outside any type and inside an
 * anonymous or local class: every type holding the offset must be a named member type of the
 * next one out, so a class declared in a method body or an expression does not count.
 */
export function namedTypeAt(
  types: readonly OutlineType[],
  offset: number,
): OutlineType | undefined {
  const holding = types.filter((type) => inside(type, offset));
  const innermost = holding.at(-1);
  let chain = 0;
  for (let at = innermost; at !== undefined; at = at.parent) {
    chain += at.kind === 'anonymous' ? holding.length + 1 : 1;
  }
  return chain === holding.length ? innermost : undefined;
}

/** A call that may run code on another thread: a thread start or an executor hand-off. */
const HAND_OFF = /\.\s*start\s*\(|(?<![\w$])(?:submit|execute|schedule[\w$]*)\s*\(|::/u;

/**
 * Whether a body of a file may hand work to another thread: it holds a lambda, a method
 * reference, an anonymous or local class, a thread start or an executor call. A best-effort
 * guard: a thread started inside a method the body calls is not seen.
 */
export function handsOff(
  file: {
    readonly clean: string;
    readonly lambdas: readonly Span[];
    readonly types: readonly OutlineType[];
  },
  body: { readonly start: number; readonly end: number },
): boolean {
  const within = (offset: number) => body.start <= offset && offset <= body.end;
  return (
    HAND_OFF.test(file.clean.slice(body.start, body.end)) ||
    file.lambdas.some(([start]) => within(start)) ||
    file.types.some((type) => within(Number(type.start)))
  );
}
