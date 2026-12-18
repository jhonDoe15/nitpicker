import type { OutlineType } from '../../../source/frames/java-members.mts';
import { closing } from '../source-facts/java-model.mts';

/**
 * The code of a file that may run later, on another thread, than the member that holds it: the
 * bodies of lambdas. Anonymous and local classes are found from the outline instead. The startup
 * fact never counts this code as startup code, since a start hook may hand it to an executor.
 */
export type LambdaBody = readonly [number, number];

const ARROW = /->/gu;
const LABEL_WORD = /(?<![\w$])(?:case|default)(?![\w$])/u;
/** How each bracket changes the nesting depth, read forwards. */
export const BRACKET_DEPTH: Readonly<Record<string, number>> = {
  '(': 1,
  '[': 1,
  '{': 1,
  ')': -1,
  ']': -1,
  '}': -1,
};
const DEPTH_BACKWARDS: Readonly<Record<string, number>> = { ')': 1, ']': 1, '(': -1, '[': -1 };
const STATEMENT_ENDS = new Set([';', '{', '}']);

function isAssignment(clean: string, at: number): boolean {
  return !'=!<>+-*/%&|^'.includes(clean.charAt(at - 1)) && clean.charAt(at + 1) !== '=';
}

function isLoneColon(clean: string, at: number): boolean {
  return clean.charAt(at - 1) !== ':' && clean.charAt(at + 1) !== ':';
}

function endsLabel(clean: string, at: number): boolean {
  const character = clean.charAt(at);
  return (
    STATEMENT_ENDS.has(character) ||
    (character === '>' && clean.charAt(at - 1) === '-') ||
    (character === ':' && isLoneColon(clean, at)) ||
    (character === '=' && isAssignment(clean, at))
  );
}

function labelText(clean: string, arrow: number): string {
  let depth = 0;
  let kept = '';
  for (const [back, character] of clean.slice(0, arrow).split('').reverse().entries()) {
    depth += DEPTH_BACKWARDS[character] ?? 0;
    if (depth < 0 || (depth === 0 && endsLabel(clean, arrow - 1 - back))) {
      return kept;
    }
    kept = (depth === 0 ? character : ' ') + kept;
  }
  return kept;
}

function lambdaEnd(clean: string, from: number): number {
  const start = clean.slice(from).search(/\S/u) + from;
  if (clean[start] === '{') {
    return closing(clean, start);
  }
  let depth = 0;
  for (const [offset, character] of clean.slice(start).split('').entries()) {
    depth += BRACKET_DEPTH[character] ?? 0;
    if (depth < 0 || (depth === 0 && (character === ',' || character === ';'))) {
      return start + offset;
    }
  }
  return clean.length;
}

/**
 * The lambda bodies of a file. An arrow ends a switch label instead when, walking back outside
 * brackets, `case` or `default` comes before any statement end, assignment, colon, other arrow or
 * opening bracket; an arrow inside brackets is a lambda passed as an argument. A label this walk
 * cannot read counts as a lambda, which keeps its code out of startup code.
 */
export function lambdasOf(clean: string): LambdaBody[] {
  return [...clean.matchAll(ARROW)]
    .filter((match) => !LABEL_WORD.test(labelText(clean, match.index)))
    .map((match) => [match.index, lambdaEnd(clean, match.index + 2)] as const);
}

function inside(type: OutlineType, offset: number): boolean {
  return Number(type.start) <= offset && offset <= Number(type.end);
}

/** A type and every type that encloses it, innermost first. */
export function enclosingTypes(type: OutlineType | undefined): OutlineType[] {
  const chain: OutlineType[] = [];
  for (let next = type; next !== undefined; next = next.parent) {
    chain.push(next);
  }
  return chain;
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
  const chain = enclosingTypes(innermost).reduce(
    (sum, type) => sum + (type.kind === 'anonymous' ? holding.length + 1 : 1),
    0,
  );
  return chain === holding.length ? innermost : undefined;
}

const HAND_OFF = new RegExp(
  [
    String.raw`\.\s*(?:start|parallel)\s*\(`,
    String.raw`\bnew\s+(?:[\w$]+\s*\.\s*)*(?:Thread|Timer)\b`,
    String.raw`(?<![\w$])(?:submit|execute|schedule[\w$]*|runAsync|supplyAsync)\s*\(`,
    String.raw`(?<![\w$])(?:invoke(?:All|Any)?|fork|parallelStream)\s*\(`,
    '::',
  ].join('|'),
  'u',
);

/**
 * Whether a body of a file may hand work to another thread: it holds a lambda, a method
 * reference, an anonymous or local class, a thread start, a new thread or timer, an executor,
 * fork-join or async hand-off or a parallel stream. Best effort: a thread started inside a method
 * the body calls is not seen.
 */
export function handsOff(
  file: {
    readonly clean: string;
    readonly lambdas: readonly LambdaBody[];
    readonly types: readonly OutlineType[];
  },
  body: { readonly start: number; readonly end: number },
): boolean {
  return (
    HAND_OFF.test(file.clean.slice(body.start, body.end)) ||
    file.lambdas.some(([start]) => within(body, start)) ||
    file.types.some((type) => within(body, Number(type.start)))
  );
}

function within(body: { readonly start: number; readonly end: number }, offset: number): boolean {
  return body.start <= offset && offset <= body.end;
}
