import {
  BACKOFF_RULE,
  INDEX_BOUND_RULE,
  NAN_GUARD_RULE,
  NEGATIVE_COUNT_RULE,
  RESPONSE_BODY_RULE,
  WALL_CLOCK_RULE,
} from '../../../catalog/rules/review-rule-names.mts';

type Found = {
  readonly name: string;
  readonly text: string;
  readonly owner: string;
  readonly rejects: boolean;
};

type ValueCheck = {
  readonly rule: string;
  readonly message: (found: Found, kotlin: boolean) => string;
  readonly allowed: string;
};

const RESPONSE_BODY_CHECK: ValueCheck = {
  rule: RESPONSE_BODY_RULE,
  message: ({ name }, kotlin) =>
    `The body of \`${name}\` is parsed as JSON before its status is checked, so an ` +
    `error page from a proxy fails as an opaque parse error and the real status is ` +
    `lost; check ` +
    `${kotlin ? '`statusCode()` or `isSuccessful`' : '`statusCode()` (or `isSuccessful()`)'} ` +
    `first and fail with it.`,
  allowed:
    'Check `statusCode()` (or `isSuccessful`) before the body is parsed, and throw with the status and body text.',
};

const NAN_GUARD_CHECK: ValueCheck = {
  rule: NAN_GUARD_RULE,
  message: ({ name }, kotlin) =>
    `\`${name}.isNaN()\` is the only check on a parsed number, but \`Infinity\` and ` +
    `\`-Infinity\` pass it (\`"Infinity"\` and \`"1e999"\` parse to them), so the ` +
    `value goes on as a limit or amount; check ` +
    `\`${kotlin ? `${name}.isFinite()` : `Double.isFinite(${name})`}\` instead.`,
  allowed:
    'Check `Double.isFinite(x)` (Kotlin `x.isFinite()`), which rejects NaN and both infinities.',
};

const NEGATIVE_COUNT_CHECK: ValueCheck = {
  rule: NEGATIVE_COUNT_RULE,
  message: ({ name, text }, kotlin) =>
    `\`${name}(${text})\` throws ` +
    `${kotlin ? '`IllegalArgumentException`' : '`IllegalArgumentException` or `NegativeArraySizeException`'} ` +
    `when the right side is larger, because the count is negative; ` +
    `${kotlin ? '`coerceAtLeast(0)`' : '`Math.max(0, ...)`'} the count, or check the ` +
    `relation of the two sides first.`,
  allowed:
    'Clamp the count with `Math.max(0, ...)` (Kotlin `coerceAtLeast(0)`), or guard it with a comparison first.',
};

const INDEX_BOUND_CHECK: ValueCheck = {
  rule: INDEX_BOUND_RULE,
  message: ({ name, owner, rejects }) =>
    rejects
      ? `The check lets \`${name} == ${owner}.size()\` through, and the read ` +
        `\`${owner}[${name}]\` is then past the end; reject with \`>=\` (\`>\` is ` +
        `right only for an insertion position).`
      : `The check accepts \`${name} == ${owner}.size()\`, and the read ` +
        `\`${owner}[${name}]\` is then past the end; accept with \`<\` (\`<=\` is ` +
        `right only for an insertion position).`,
  allowed:
    'Compare with `index >= size` (reject) or `index < size` (accept) before a read; ' +
    '`>` and `<=` are right only for insertion positions.',
};

const BACKOFF_CHECK: ValueCheck = {
  rule: BACKOFF_RULE,
  message: ({ name }, kotlin) =>
    `The delay is multiplied by \`1 ${kotlin ? 'shl' : '<<'} ${name}\`, but nothing ` +
    `keeps \`${name}\` below about 30, so for a large attempt count the product ` +
    `overflows and the delay turns negative or small; cap the exponent, or use ` +
    `\`Math.multiplyExact\` and fall back to the maximum delay.`,
  allowed:
    'Cap the exponent (`Math.min(attempt, 20)`), compare the attempt with a limit ' +
    'first, or use `Math.multiplyExact` and fall back to the maximum delay.',
};

const WALL_CLOCK_CHECK: ValueCheck = {
  rule: WALL_CLOCK_RULE,
  message: ({ name }) =>
    `\`${name}\` is read from the wall clock and only used to measure elapsed time, ` +
    `but the clock jumps with NTP corrections and VM pauses, so a timeout fires ` +
    `early or never and a duration turns negative; use \`System.nanoTime()\` (Kotlin ` +
    `\`TimeSource.Monotonic\`) or a \`Stopwatch\`.`,
  allowed:
    'Read `System.nanoTime()` (Kotlin `TimeSource.Monotonic.markNow()`) for both ' +
    'ends, or use a `Stopwatch` or a Micrometer `Timer.Sample`.',
};

export const VALUE_CHECKS: readonly ValueCheck[] = [
  RESPONSE_BODY_CHECK,
  NAN_GUARD_CHECK,
  NEGATIVE_COUNT_CHECK,
  INDEX_BOUND_CHECK,
  BACKOFF_CHECK,
  WALL_CLOCK_CHECK,
];
