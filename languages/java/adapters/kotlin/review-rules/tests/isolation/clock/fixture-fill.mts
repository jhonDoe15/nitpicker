import type { Span, TestScanned } from '../../typed/discovery-types.mts';
import { groupOf } from '../../typed/indexing.mts';
import type { ClockHit } from '../../typed/rule-types.mts';
import { closeOf, escapeRegExp } from '../../discovery/text-scan.mts';
import { functionAround } from '../../global-state/state-restores.mts';

const CHECK_NAMES = [
  'assert\\w*|verify\\w*|then|should\\w*|expect\\w*|andExpect\\w*|check\\w*',
  'isEqualTo\\w*|isSameAs|isGreater\\w*|isLess\\w*|isCloseTo\\w*|equals',
].join('|');
const ASSERTING = new RegExp(
  [
    `(?<![\\w.\`])(?:\\w+\\s*\\.\\s*)*(?:${CHECK_NAMES})(?![\\w\`])`,
    `\\.\\s*(?:${CHECK_NAMES})(?![\\w\`])`,
    '[=!]=',
  ].join('|'),
  'u',
);
const ASSIGNMENT = /^\s*[\w.?!\]\[]+\s*[-+*/]?=(?!=)/u;
const BINDING = /^\s*(?:val|var)\s+(\w+)/u;
const WRAPPER = /^\s*(?:return\s+)?\w+(?:\s*\([^{}]*\))?\s*\{/u;
const CONTINUED_BEFORE = /(?:[-=(,.&|+*/%?:<[]|->)\s*$/u;
const CONTINUED_AFTER = /^\s*(?:[.?:)\]}+&|=-]|\?\.|\{|as\s|shouldBe|shouldNotBe|should[A-Z])/u;
const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

function statementsIn(code: string, { start, end }: Span): Span[] {
  const found: Span[] = [];
  let depth = 0;
  let from = start;
  for (let at = start; at < end; at += 1) {
    const char = code[at] ?? '';
    depth += OPENERS.has(char) ? 1 : 0;
    depth -= CLOSERS.has(char) ? 1 : 0;
    const breaks =
      char === ';' ||
      (char === '\n' &&
        !CONTINUED_BEFORE.test(code.slice(from, at)) &&
        !CONTINUED_AFTER.test(code.slice(at + 1, end)));
    if (depth === 0 && breaks) {
      found.push({ start: from, end: at });
      from = at + 1;
    }
  }
  found.push({ start: from, end });
  return found.filter((span) => code.slice(span.start, span.end).trim() !== '');
}

function unwrapped(scanned: TestScanned, body: Span): Span {
  const { code } = scanned;
  const statements = statementsIn(code, body);
  const only = statements.length === 1 ? statements[0] : undefined;
  if (only === undefined) {
    return body;
  }
  const head = WRAPPER.exec(code.slice(only.start, only.end));
  if (head === null) {
    return body;
  }
  const open = only.start + head[0].length - 1;
  const close = closeOf(scanned, open);
  return code.slice(close + 1, only.end).trim() === ''
    ? unwrapped(scanned, { start: open + 1, end: close })
    : body;
}

function sourceOf(scanned: TestScanned, { start, end }: Span): string {
  return scanned.source.slice(start, end);
}

function asserts(scanned: TestScanned, { start, end }: Span): boolean {
  return ASSERTING.test(scanned.code.slice(start, end));
}

function mentions(text: string, name: string): boolean {
  return new RegExp(String.raw`(?<![\w.\x60])${escapeRegExp(name)}(?![\w\x60])`, 'u').test(text);
}

function readBack(
  scanned: TestScanned,
  statements: Span[],
  statement: Span,
  name: string,
): boolean {
  const asserted = scanned.code.slice(statement.start, statement.end);
  const word = escapeRegExp(name);
  return statements.some((other) => {
    const written = scanned.code.slice(other.start, other.end);
    const setter = new RegExp(String.raw`\.set(\w+)\s*\(\s*${word}\s*\)`, 'u').exec(written);
    const assigned = new RegExp(String.raw`\.(\w+)\s*=\s*${word}\s*$`, 'u').exec(written);
    const property = setter === null ? assigned : setter;
    if (property === null) {
      return false;
    }
    const field = escapeRegExp(groupOf(property, 1));
    return new RegExp(String.raw`\.(?:(?:get|is))?${field}(?![\w=])(?!\s*=[^=])`, 'iu').test(
      asserted,
    );
  });
}

export function fillsFixture(scanned: TestScanned, read: ClockHit, tests: Span[]): boolean {
  const body =
    functionAround(scanned, read.offset)?.body ??
    tests.find(({ start, end }) => start <= read.offset && read.offset < end);
  if (body === undefined) {
    return false;
  }
  const statements = statementsIn(scanned.code, unwrapped(scanned, body));
  const at = statements.findIndex(({ start, end }) => start <= read.offset && read.offset < end);
  const statement = statements[at];
  if (statement === undefined || asserts(scanned, statement)) {
    return false;
  }
  const text = scanned.code.slice(statement.start, statement.end);
  if (ASSIGNMENT.test(text)) {
    return false;
  }
  const name = BINDING.exec(text)?.[1];
  return (
    name === undefined ||
    statements
      .slice(at + 1)
      .every(
        (later) =>
          !asserts(scanned, later) ||
          !mentions(sourceOf(scanned, later), name) ||
          readBack(scanned, statements, later, name),
      )
  );
}
