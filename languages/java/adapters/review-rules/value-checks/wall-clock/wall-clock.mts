import { textAt } from '../../../reuse/source/jvm-members.mts';
import { lineAt, openerAt } from '../../hidden-fields/own-regions.mts';
import { WALL_CLOCK_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { startsNewLine } from '../../max-value-sums/source/source-file.mts';
import { declarations, eachFrame, ownUses, statementEnd, textsOf } from '../scan.mts';
import type { ValueCheck, ValueFound } from '../scan.mts';
import type { Frame, SourceFile, Span } from '../../max-value-sums/sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

const WALL_STATIC = new Set([
  'Instant',
  'LocalDateTime',
  'ZonedDateTime',
  'OffsetDateTime',
  'LocalTime',
]);
const CLOCK_METHODS = new Set(['instant', 'millis']);
const RELATIONS = new Set(['<', '>', '<=', '>=']);
const SUBTRACTION_WINDOW = 8;
const BETWEEN_WINDOW = 12;
const RECORDERS = /^(?:record|observe|timing|distribution)/u;

type Uses = { readonly range: Span; readonly use: number; readonly walls: ReadonlySet<string> };

function isWallCall(tokens: readonly Token[], index: number): boolean {
  const text = textAt(tokens, index);
  const owner = textAt(tokens, index - 2);
  if (textAt(tokens, index - 1) !== '.') {
    return false;
  }
  if (text === 'currentTimeMillis') {
    return owner === 'System';
  }
  const now = text === 'now' && WALL_STATIC.has(owner);
  const clocked = CLOCK_METHODS.has(text) && /clock/iu.test(owner);
  return textAt(tokens, index + 1) === '(' && (now || clocked);
}

function isWallRead(tokens: readonly Token[], from: number, to: number): boolean {
  return [...tokens.slice(from, to).keys()].some((offset) => isWallCall(tokens, from + offset));
}

function wallNames(source: SourceFile, range: Span): Set<string> {
  const { tokens } = source;
  return new Set(
    declarations(source, range)
      .filter((each) => isWallRead(tokens, each.at + 2, each.end))
      .map(({ name }) => name),
  );
}

function elapsedUse(source: SourceFile, { range, use, walls }: Uses): boolean {
  const { tokens } = source;
  const before = textAt(tokens, use - 1);
  const subtraction =
    before === '-' &&
    (isWallRead(tokens, Math.max(range.from, use - SUBTRACTION_WINDOW), use - 1) ||
      walls.has(textAt(tokens, use - 2)));
  const between =
    textsOf(source, use - 2, use).join('') === 'between(' &&
    isWallRead(tokens, use, use + BETWEEN_WINDOW);
  return subtraction || between;
}

function statementStart(source: SourceFile, range: Span, use: number): number {
  const { tokens } = source;
  function startsAt(start: number): boolean {
    return (
      [';', '{', '}'].includes(textAt(tokens, start - 1)) ||
      (source.kotlin && startsNewLine(tokens, start))
    );
  }
  const offset = tokens
    .slice(range.from, use + 1)
    .findLastIndex((_, at) => at > 0 && startsAt(range.from + at));
  return range.from + Math.max(offset, 0);
}

function usedAsLimit(source: SourceFile, range: Span, use: number): boolean {
  const { tokens } = source;
  const end = statementEnd(source, use);
  const statement = tokens.slice(statementStart(source, range, use), end);
  if (statement.some(({ text }) => RELATIONS.has(text))) {
    return true;
  }
  return statement.some(
    ({ text }, index) => RECORDERS.test(text) && statement[index + 1]?.text === '(',
  );
}

function reachesSink(source: SourceFile, range: Span, use: number): boolean {
  if (usedAsLimit(source, range, use)) {
    return true;
  }
  const { tokens } = source;
  const declared = declarations(source, range).find(({ at, end }) => at < use && use < end);
  if (declared === undefined) {
    return false;
  }
  return ownUses(source, { from: declared.end, to: range.to }, declared.name).some(
    (next) =>
      RELATIONS.has(textAt(tokens, next + 1)) ||
      RELATIONS.has(textAt(tokens, next - 1)) ||
      RECORDERS.test(textAt(tokens, openerAt(source, next) - 1)),
  );
}

function findIn(source: SourceFile, range: Span, frame: Frame): ValueFound[] {
  const walls = wallNames(source, range);
  const { tokens } = source;
  const found: ValueFound[] = [];
  for (const declaration of declarations(source, range)) {
    if (!walls.has(declaration.name)) {
      continue;
    }
    const uses = ownUses(source, { from: declaration.end, to: range.to }, declaration.name);
    const elapsed = uses.map((use) => elapsedUse(source, { range, use, walls }));
    if (
      uses.length > 0 &&
      elapsed.every(Boolean) &&
      uses.some((use) => reachesSink(source, range, use))
    ) {
      found.push({
        line: lineAt(source, declaration.at, 0),
        name: declaration.name,
        method: frame.name,
      });
    }
  }
  return found;
}

export const WALL_CLOCK_CHECK: ValueCheck = {
  rule: WALL_CLOCK_RULE,
  find: (source) => eachFrame(source, (range, frame) => findIn(source, range, frame)),
  message: ({ name }) =>
    `\`${name}\` is read from the wall clock and only used to measure elapsed time, ` +
    `but the clock jumps with NTP corrections and VM pauses, so a timeout fires ` +
    `early or never and a duration turns negative; use \`System.nanoTime()\` (Kotlin ` +
    `\`TimeSource.Monotonic\`) or a \`Stopwatch\`.`,
  allowed:
    'Read `System.nanoTime()` (Kotlin `TimeSource.Monotonic.markNow()`) for both ' +
    'ends, or use a `Stopwatch` or a Micrometer `Timer.Sample`.',
};
