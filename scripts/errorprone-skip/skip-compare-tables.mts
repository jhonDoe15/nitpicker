// The pure parts of skip-compare.mts: reading `time` output, comparing findings, naming the outcome of a source set from
// the plan's log lines, and the tables. Kept apart so a test can run them without a JDK or the engine.

export type Finding = {
  readonly file: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

export type Cost = { readonly wallMs: number; readonly cpuMs: number; readonly peakKb: number };

export type Outcome = {
  readonly kind: 'none' | 'narrowed' | 'whole';
  readonly reason: string;
};

export type Difference = { readonly side: 'missed' | 'extra'; readonly finding: Finding };

export type SetResult = {
  readonly name: string;
  readonly outcome: Outcome;
  readonly same: number;
  readonly missed: number;
  readonly extra: number;
  readonly differences: readonly Difference[];
  readonly whole: Cost;
  readonly planned: Cost;
};

const NO_COST: Cost = { wallMs: 0, cpuMs: 0, peakKb: 0 };
const MILLISECONDS = 1000;
const KIBIBYTE = 1024;
const MEBIBYTE = 1024;
const MAC_TIMES = /^\s*[\d.]+ real\s+([\d.]+) user\s+([\d.]+) sys\s*$/mu;
const MAC_PEAK = /^\s*(\d+)\s+maximum resident set size\s*$/mu;
const LINUX_USER = /^\s*User time \(seconds\): ([\d.]+)\s*$/mu;
const LINUX_SYSTEM = /^\s*System time \(seconds\): ([\d.]+)\s*$/mu;
const LINUX_PEAK = /^\s*Maximum resident set size \(kbytes\): (\d+)\s*$/mu;

/**
 * The CPU time and peak memory `/usr/bin/time` printed at the end of stderr, from either its macOS (`-l`) or its Linux
 * (`-v`) output; a stderr with neither gives zeros. Wall time is measured by the caller.
 */
export function timeOf(stderr: string): { readonly cpuMs: number; readonly peakKb: number } {
  const mac = MAC_TIMES.exec(stderr);
  if (mac !== null) {
    const peak = Number(MAC_PEAK.exec(stderr)?.[1] ?? 0);
    return {
      cpuMs: (Number(mac[1]) + Number(mac[2])) * MILLISECONDS,
      peakKb: Math.round(peak / KIBIBYTE),
    };
  }
  const user = LINUX_USER.exec(stderr);
  const system = LINUX_SYSTEM.exec(stderr);
  if (user === null || system === null) {
    return { cpuMs: 0, peakKb: 0 };
  }
  return {
    cpuMs: (Number(user[1]) + Number(system[1])) * MILLISECONDS,
    peakKb: Number(LINUX_PEAK.exec(stderr)?.[1] ?? 0),
  };
}

/** Costs of steps that run one after the other: time adds up, memory is the largest of them. */
export function inSequence(costs: readonly Cost[]): Cost {
  return costs.reduce(
    (total, cost) => ({
      wallMs: total.wallMs + cost.wallMs,
      cpuMs: total.cpuMs + cost.cpuMs,
      peakKb: Math.max(total.peakKb, cost.peakKb),
    }),
    NO_COST,
  );
}

function keyOf({ file, line, column, message }: Finding): string {
  return JSON.stringify([file, line, column, message.split('\n')[0]]);
}

function counted(findings: readonly Finding[]): Map<string, { count: number; finding: Finding }> {
  const counts = new Map<string, { count: number; finding: Finding }>();
  for (const finding of findings) {
    const entry = counts.get(keyOf(finding)) ?? { count: 0, finding };
    entry.count += 1;
    counts.set(keyOf(finding), entry);
  }
  return counts;
}

/**
 * What the plan reports against whole Error Prone: findings in both, only in whole (missed) and
 * only in the plan (extra).
 */
export function compareFindings(
  whole: readonly Finding[],
  planned: readonly Finding[],
): Pick<SetResult, 'same' | 'missed' | 'extra' | 'differences'> {
  const expected = counted(whole);
  const found = counted(planned);
  let same = 0;
  const differences: Difference[] = [];
  for (const [key, { count, finding }] of expected) {
    const got = found.get(key)?.count ?? 0;
    same += Math.min(count, got);
    differences.push(
      ...Array<Difference>(Math.max(count - got, 0)).fill({ side: 'missed', finding }),
    );
  }
  for (const [key, { count, finding }] of found) {
    const had = expected.get(key)?.count ?? 0;
    differences.push(
      ...Array<Difference>(Math.max(count - had, 0)).fill({ side: 'extra', finding }),
    );
  }
  return {
    same,
    missed: differences.filter(({ side }) => side === 'missed').length,
    extra: differences.filter(({ side }) => side === 'extra').length,
    differences,
  };
}

const NONE_LINE = /^nitpicker: Error Prone does not compile \S+: (.+)$/mu;
const NARROWED_LINE = /^nitpicker: Error Prone compiles \d+ of \d+ files of \S+ for (\d+) checks/mu;
const WHOLE_LINE = /^nitpicker: Error Prone compiles \S+ whole: (.+)$/mu;
const FAILED_LINE =
  /^nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: (.+)$/mu;
const UNPLANNED = 'the engine step wrote no plan';

/** The outcome of a source set from the log of the engine step, which says what Error Prone does and why. */
export function outcomeOf(log: string): Outcome {
  const none = NONE_LINE.exec(log);
  if (none?.[1] !== undefined) {
    return { kind: 'none', reason: none[1] };
  }
  const narrowed = NARROWED_LINE.exec(log);
  if (narrowed?.[1] !== undefined) {
    return { kind: 'narrowed', reason: `${narrowed[1]} checks the engine does not run` };
  }
  const whole = WHOLE_LINE.exec(log)?.[1] ?? FAILED_LINE.exec(log)?.[1];
  return { kind: 'whole', reason: whole ?? UNPLANNED };
}

function seconds(ms: number): string {
  return (ms / MILLISECONDS).toFixed(1);
}

function megabytes(kb: number): string {
  return String(Math.round(kb / MEBIBYTE));
}

function percent(part: number, total: number): string {
  return total === 0 ? '0%' : `${String(Math.round((part / total) * 100))}%`;
}

function costCells({ wallMs, cpuMs, peakKb }: Cost): string[] {
  return [seconds(wallMs), seconds(cpuMs), megabytes(peakKb)];
}

/** One row per source set: outcome, findings same / missed / extra, and wall s, CPU s and peak MB of both sides. */
export function setTable(results: readonly SetResult[]): string {
  const header = [
    ...['source set', 'outcome', 'same', 'missed', 'extra'],
    ...['whole wall s', 'whole cpu s', 'whole MB', 'plan wall s', 'plan cpu s', 'plan MB'],
  ];
  const rows = results.map((result) => [
    ...[result.name, `${result.outcome.kind}: ${result.outcome.reason}`],
    ...[String(result.same), String(result.missed), String(result.extra)],
    ...costCells(result.whole),
    ...costCells(result.planned),
  ]);
  return markdown([header, ...rows]);
}

function markdown(rows: readonly (readonly string[])[]): string {
  const [header = [], ...body] = rows;
  const line = (cells: readonly string[]): string => `| ${cells.join(' | ')} |`;
  return [line(header), line(header.map(() => '---')), ...body.map(line)].join('\n');
}

/**
 * The summary of a project: the share of source sets in each outcome, the reasons that keep source sets on Error
 * Prone ranked by the whole run's time, the finding totals and the timing of both sides.
 */
export function summary(project: string, results: readonly SetResult[]): string {
  const kinds = ['none', 'narrowed', 'whole'] as const;
  const shares = kinds.map((kind) => {
    const count = results.filter(({ outcome }) => outcome.kind === kind).length;
    return [kind, String(count), percent(count, results.length)];
  });
  const stays = new Map<string, { sets: number; wallMs: number }>();
  for (const { outcome, whole } of results.filter(({ outcome: found }) => found.kind !== 'none')) {
    const entry = stays.get(`${outcome.kind}: ${outcome.reason}`) ?? { sets: 0, wallMs: 0 };
    stays.set(`${outcome.kind}: ${outcome.reason}`, {
      sets: entry.sets + 1,
      wallMs: entry.wallMs + whole.wallMs,
    });
  }
  const ranked = [...stays].toSorted(([, first], [, second]) => second.wallMs - first.wallMs);
  const total = (pick: (result: SetResult) => number): number =>
    results.reduce((sum, result) => sum + pick(result), 0);
  const whole = inSequence(results.map((result) => result.whole));
  const planned = inSequence(results.map((result) => result.planned));
  return [
    `## ${project}`,
    '',
    markdown([['outcome', 'source sets', 'share'], ...shares]),
    '',
    markdown([
      ['reason Error Prone still compiles', 'source sets', 'whole run wall s'],
      ...ranked.map(([reason, { sets, wallMs }]) => [reason, String(sets), seconds(wallMs)]),
    ]),
    '',
    [
      `Findings: same ${String(total((result) => result.same))}`,
      `missed ${String(total((result) => result.missed))}`,
      `extra ${String(total((result) => result.extra))}`,
    ].join(', '),
    '',
    markdown([
      ['Error Prone step', 'wall s', 'cpu s', 'peak MB'],
      ['whole', ...costCells(whole)],
      ['plan (engine and Error Prone)', ...costCells(planned)],
    ]),
  ].join('\n');
}

/** Every finding difference with the source set it is in, so each one can be given its cause. */
export function differenceList(results: readonly SetResult[]): string {
  return results
    .flatMap(({ name, differences }) =>
      differences.map(({ side, finding }) => {
        const place = `${finding.file}:${String(finding.line)}:${String(finding.column)}`;
        return `${side} ${name} ${place} ${finding.message.split('\n')[0] ?? ''}`;
      }),
    )
    .join('\n');
}
