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
const ASSIGNMENT = /^\s*[\w.?!\][]+\s*[-+*/]?=(?!=)/u;
const BINDING = /^\s*va[lr]\s+(\w+)/u;
const DESTRUCTURING = /^\s*va[lr]\s*\(([^)]*)\)/u;
const RETURN = /^\s*return(?![\w@])/u;
const WRAPPER = /^\s*(?:return\s+)?\w+(?:\s*\([^{}]*\))?\s*\{/u;
const CONTINUED_BEFORE = /(?:[-=(,.&|+*/%?:<[]|->)\s*$/u;
const CONTINUED_AFTER = /^\s*(?:[.?:)\]}+&|={-]|as\s|should[A-Z])/u;
const MARKS = /[()[\]{};\n]/gu;
const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

function breaksStatement(code: string, line: Span, end: number): boolean {
  const char = code[line.end];
  return (
    char === ';' ||
    (char === '\n' &&
      !CONTINUED_BEFORE.test(code.slice(line.start, line.end)) &&
      !CONTINUED_AFTER.test(code.slice(line.end + 1, end)))
  );
}

function statementsIn(code: string, { start, end }: Span): Span[] {
  const found: Span[] = [];
  let depth = 0;
  let from = start;
  for (const mark of code.slice(start, end).matchAll(MARKS)) {
    const at = start + mark.index;
    const [char] = mark;
    depth += OPENERS.has(char) ? 1 : 0;
    depth -= CLOSERS.has(char) ? 1 : 0;
    if (depth === 0 && breaksStatement(code, { start: from, end: at }, end)) {
      found.push({ start: from, end: at });
      from = at + 1;
    }
  }
  found.push({ start: from, end });
  return found.filter((span) => code.slice(span.start, span.end).trim() !== '');
}

function lambdaBody(scanned: TestScanned, body: Span): Span | undefined {
  const { code } = scanned;
  const [only, ...rest] = statementsIn(code, body);
  if (only === undefined || rest.length > 0) {
    return undefined;
  }
  const head = WRAPPER.exec(code.slice(only.start, only.end));
  if (head === null) {
    return undefined;
  }
  const open = only.start + head[0].length - 1;
  const close = closeOf(scanned, open);
  return code.slice(close + 1, only.end).trim() === ''
    ? { start: open + 1, end: close }
    : undefined;
}

function unwrapped(scanned: TestScanned, body: Span): Span {
  const inner = lambdaBody(scanned, body) ?? body;
  return lambdaBody(scanned, inner) ?? inner;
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
  { statements, asserted }: { statements: Span[]; asserted: Span },
  name: string,
): boolean {
  const checked = scanned.code.slice(asserted.start, asserted.end);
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
      checked,
    );
  });
}

function boundNames(statement: string): string[] {
  const destructured = DESTRUCTURING.exec(statement);
  if (destructured !== null) {
    return groupOf(destructured, 1)
      .split(',')
      .map((part) => part.replace(/:.*/u, '').trim());
  }
  const single = BINDING.exec(statement)?.[1];
  return single === undefined ? [] : [single];
}

function returnedByHelper(
  scanned: TestScanned,
  { body, read, tests }: { body: Span; read: ClockHit; tests: Span[] },
): boolean {
  const inTest = tests.some(({ start, end }) => start <= read.offset && read.offset < end);
  return !inTest && scanned.code.slice(0, body.start).trimEnd().endsWith('=');
}

function fillingNames(scanned: TestScanned, statement: Span | undefined): string[] | undefined {
  if (statement === undefined || asserts(scanned, statement)) {
    return undefined;
  }
  const text = scanned.code.slice(statement.start, statement.end);
  return ASSIGNMENT.test(text) || RETURN.test(text) ? undefined : boundNames(text);
}

export function fillsFixture(scanned: TestScanned, read: ClockHit, tests: Span[]): boolean {
  const body =
    functionAround(scanned, read.offset)?.body ??
    tests.find(({ start, end }) => start <= read.offset && read.offset < end);
  if (body === undefined || returnedByHelper(scanned, { body, read, tests })) {
    return false;
  }
  const statements = statementsIn(scanned.code, unwrapped(scanned, body));
  const at = statements.findIndex(({ start, end }) => start <= read.offset && read.offset < end);
  const names = fillingNames(scanned, statements[at]);
  if (names === undefined) {
    return false;
  }
  return statements
    .slice(at + 1)
    .every((later) =>
      names.every(
        (name) =>
          !asserts(scanned, later) ||
          !mentions(sourceOf(scanned, later), name) ||
          readBack(scanned, { statements, asserted: later }, name),
      ),
    );
}
