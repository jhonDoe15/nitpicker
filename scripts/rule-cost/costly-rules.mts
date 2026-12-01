export type RuleTime = { readonly rule: string; readonly ms: number };
export type RuleCost = RuleTime & { readonly timesMean: number; readonly costly: boolean };
type RulePass = {
  readonly rules?: Readonly<Record<string, { readonly total?: number }>> | undefined;
};
export type TimedResult = {
  readonly stats?:
    | { readonly times?: { readonly passes?: readonly RulePass[] | undefined } | undefined }
    | undefined;
};

const COSTLY_FACTOR = 15;
const DEFAULT_FILES = 400;
const LISTED = 15;
const TIME_WIDTH = 8;
const FACTOR_WIDTH = 6;
const KNOWN_COSTLY = new Map([
  ['nitpicker/no-decided-condition', 'asks the solver about each condition'],
  [
    'nitpicker/no-presence-truthiness',
    'resolves, once per program, the calls and writes that pass an empty string, 0 or false',
  ],
  [
    'nitpicker/hover-test-needs-keyboard',
    'the first React test rule on a file follows its imports to find test helpers; the others reuse that',
  ],
]);

export function ruleTimes(results: readonly TimedResult[]): RuleTime[] {
  const totals = new Map<string, number>();
  for (const pass of results.flatMap((result) => result.stats?.times?.passes ?? [])) {
    for (const [rule, time] of Object.entries(pass.rules ?? {})) {
      totals.set(rule, (totals.get(rule) ?? 0) + (time.total ?? 0));
    }
  }
  return [...totals].map(([rule, ms]) => ({ rule, ms }));
}

/**
 * The rules by time, slowest first. A rule is costly when it takes `factor` times the mean of all
 * the rules or more.
 */
export function ruleCosts(times: readonly RuleTime[], factor = COSTLY_FACTOR): RuleCost[] {
  const mean = times.reduce((sum, { ms }) => sum + ms, 0) / Math.max(times.length, 1);
  return times
    .map(({ rule, ms }) => {
      const timesMean = mean > 0 ? ms / mean : 0;
      return { rule, ms, timesMean, costly: timesMean >= factor };
    })
    .toSorted((first, second) => second.ms - first.ms);
}

export function unexpectedCosts(
  costs: readonly RuleCost[],
  known: ReadonlySet<string>,
): RuleCost[] {
  return costs.filter(({ rule, costly }) => costly && !known.has(rule));
}

export function evenSample<Item>(items: readonly Item[], count: number): Item[] {
  const taken = Math.min(count, items.length);
  return Array.from(
    { length: taken },
    (_, index) => items[Math.floor((index * items.length) / taken)],
  ).filter((item) => item !== undefined);
}

/** The number of files to sample: the command line's count, or 400 without one. */
export function sampleCount(requested: string | undefined): number {
  const count = Number(requested ?? DEFAULT_FILES);
  if (!Number.isInteger(count) || count < 1) {
    throw new Error(
      `The number of files to sample must be a positive whole number, not ${String(requested)}`,
    );
  }
  return count;
}

function costLine({ rule, ms, timesMean, costly }: RuleCost): string {
  const note = costly ? `  (costly: ${KNOWN_COSTLY.get(rule) ?? 'not expected'})` : '';
  const time = `${String(Math.round(ms)).padStart(TIME_WIDTH)} ms`;
  return `${time}  ${timesMean.toFixed(1).padStart(FACTOR_WIDTH)}x  ${rule}${note}`;
}

function verdict(unexpected: readonly RuleCost[]): string {
  return unexpected.length === 0
    ? 'No rule outside the known costly ones takes fifteen times the mean.'
    : `Fifteen times the mean or more: ${unexpected.map(({ rule }) => rule).join(', ')}. ` +
        'Make the rule cheaper, or add it to KNOWN_COSTLY in scripts/rule-cost/costly-rules.mts ' +
        'with the reason in the pull request.';
}

/**
 * What rules:cost prints for the rule costs over the sampled files, and its exit code: 1 when a rule outside the
 * known costly ones takes fifteen times the mean or more.
 */
export function costReport(
  costs: readonly RuleCost[],
  fileCount: number,
  typeMs: number,
): { readonly text: string; readonly exitCode: number } {
  const files = String(fileCount);
  const unexpected = unexpectedCosts(costs, new Set(KNOWN_COSTLY.keys()));
  const text = [
    `Rule time over ${files} files, ${String(costs.length)} rules; x = times the mean rule:`,
    `Type program build and type check of the ${files} sampled files: ` +
      `${String(Math.round(typeMs))} ms (not in the rule times).`,
    ...costs.slice(0, LISTED).map(costLine),
    verdict(unexpected),
    '',
  ].join('\n');
  return { text, exitCode: unexpected.length === 0 ? 0 : 1 };
}
