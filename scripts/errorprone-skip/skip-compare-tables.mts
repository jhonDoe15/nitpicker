export type Finding = {
  readonly file: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

export type Cost = { readonly wallMs: number; readonly cpuMs: number; readonly peakKb: number };

/** The counts of the engine's call audit on a source set and the calls where its method differs from javac's. */
export type CallAudit = {
  readonly compared: number;
  readonly matched: number;
  readonly differ: number;
  readonly unresolved: number;
  readonly unmatched: number;
  readonly differing: readonly Finding[];
};

export type Outcome = {
  readonly kind: 'none' | 'narrowed' | 'whole';
  readonly reason: string;
};

const MISSED = 'missed';
const EXTRA = 'extra';

type Difference = { readonly side: typeof MISSED | typeof EXTRA; readonly finding: Finding };

export type SetResult = {
  readonly name: string;
  readonly outcome: Outcome;
  readonly same: number;
  readonly missed: number;
  readonly extra: number;
  readonly differences: readonly Difference[];
  readonly whole: Cost;
  readonly planned: Cost;
  readonly audit?: CallAudit | undefined;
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

function firstLine(text: string): string {
  return text.split('\n', 1).join('');
}

function keyOf({ file, line, column, message }: Finding): string {
  return JSON.stringify([file, line, column, firstLine(message)]);
}

type Counted = Map<string, { count: number; finding: Finding }>;

function counted(findings: readonly Finding[]): Counted {
  const counts: Counted = new Map();
  for (const finding of findings) {
    const entry = counts.get(keyOf(finding)) ?? { count: 0, finding };
    entry.count += 1;
    counts.set(keyOf(finding), entry);
  }
  return counts;
}

function countIn(counts: Counted, key: string): number {
  return counts.get(key)?.count ?? 0;
}

function surplus(side: Difference['side'], counts: Counted, other: Counted): Difference[] {
  return [...counts].flatMap(([key, { count, finding }]) =>
    Array.from({ length: Math.max(count - countIn(other, key), 0) }, () => ({ side, finding })),
  );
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
  const missed = surplus(MISSED, expected, found);
  const extra = surplus(EXTRA, found, expected);
  return {
    same: whole.length - missed.length,
    missed: missed.length,
    extra: extra.length,
    differences: [...missed, ...extra],
  };
}

const NONE_LINE = /^nitpicker: Error Prone does not compile \S+: (.+)$/mu;
const NARROWED_LINE = /^nitpicker: Error Prone compiles \d+ of \d+ files of \S+ for (\d+) checks/mu;
const WHOLE_LINE = /^nitpicker: Error Prone compiles \S+ whole: (.+)$/mu;
const FAILED_LINE =
  /^nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: (.+)$/mu;
const UNPLANNED = 'the engine step wrote no plan';

function captured(pattern: RegExp, log: string): string | undefined {
  return pattern.exec(log)?.[1];
}

/** The outcome of a source set from the log of the engine step, which says what Error Prone does and why. */
export function outcomeOf(log: string): Outcome {
  const none = captured(NONE_LINE, log);
  if (none !== undefined) {
    return { kind: 'none', reason: none };
  }
  const narrowed = captured(NARROWED_LINE, log);
  if (narrowed !== undefined) {
    return { kind: 'narrowed', reason: `${narrowed} checks the engine does not run` };
  }
  const reason = captured(WHOLE_LINE, log) ?? captured(FAILED_LINE, log) ?? UNPLANNED;
  return { kind: 'whole', reason };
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
    ...['source set', 'outcome', 'same', MISSED, EXTRA],
    ...['whole wall s', 'whole cpu s', 'whole MB', 'plan wall s', 'plan cpu s', 'plan MB'],
  ];
  const rows = results.map((result) => [
    ...[result.name, `${result.outcome.kind}: ${result.outcome.reason}`],
    ...[String(result.same), String(result.missed), String(result.extra)],
    ...costCells(result.whole),
    ...costCells(result.planned),
  ]);
  return markdown(header, rows);
}

function markdownLine(cells: readonly string[]): string {
  return `| ${cells.join(' | ')} |`;
}

function markdown(header: readonly string[], body: readonly (readonly string[])[]): string {
  return [header, header.map(() => '---'), ...body].map(markdownLine).join('\n');
}

function totalOf(results: readonly SetResult[], pick: (result: SetResult) => number): number {
  return results.reduce((sum, result) => sum + pick(result), 0);
}

const AUDIT_COUNTS = ['compared', 'matched', 'differ', 'unresolved', 'unmatched'] as const;

function auditSummary(results: readonly SetResult[]): string[] {
  const audits = results.flatMap(({ audit }) => (audit === undefined ? [] : [audit]));
  if (audits.length === 0) {
    return [];
  }
  const counts = AUDIT_COUNTS.map(
    (count) => `${count} ${String(audits.reduce((sum, audit) => sum + audit[count], 0))}`,
  );
  return ['', `Call audit (${String(audits.length)} source sets): ${counts.join(', ')}`];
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
  const whole = inSequence(results.map((result) => result.whole));
  const planned = inSequence(results.map((result) => result.planned));
  return [
    `## ${project}`,
    '',
    markdown(['outcome', 'source sets', 'share'], shares),
    '',
    markdown(
      ['reason Error Prone still compiles', 'source sets', 'whole run wall s'],
      ranked.map(([reason, { sets, wallMs }]) => [reason, String(sets), seconds(wallMs)]),
    ),
    '',
    [
      `Findings: same ${String(totalOf(results, (result) => result.same))}`,
      `${MISSED} ${String(totalOf(results, (result) => result.missed))}`,
      `${EXTRA} ${String(totalOf(results, (result) => result.extra))}`,
    ].join(', '),
    ...auditSummary(results),
    '',
    markdown(
      ['Error Prone step', 'wall s', 'cpu s', 'peak MB'],
      [
        ['whole', ...costCells(whole)],
        ['plan (engine and Error Prone)', ...costCells(planned)],
      ],
    ),
  ].join('\n');
}

function differenceLine(side: string, name: string, finding: Finding): string {
  const place = `${finding.file}:${String(finding.line)}:${String(finding.column)}`;
  return `${side} ${name} ${place} ${firstLine(finding.message)}`;
}

/**
 * Every finding difference with the source set it is in, so each one can be given its cause, then every call whose
 * method the engine resolves differently from javac (`call`), which may be the cause.
 */
export function differenceList(results: readonly SetResult[]): string {
  return results
    .flatMap(({ name, differences, audit }) => [
      ...differences.map(({ side, finding }) => differenceLine(side, name, finding)),
      ...(audit?.differing ?? []).map((finding) => differenceLine('call', name, finding)),
    ])
    .join('\n');
}
