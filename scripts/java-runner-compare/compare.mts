import { tmpdir } from 'node:os';
import { fieldOf, listOf, textOf } from '../../shared/values/readers.mts';

const TEMPORARY = tmpdir().replaceAll(/[$()*+.?[\\\]^{|}]/gu, '\\$&');
const RUN_FOLDER = new RegExp(
  String.raw`/build/nitpicker[^/\s"\\]*|${TEMPORARY}(?:/nitpicker-[\w-]+)+`,
  'gu',
);
const LEFT_TO_GRADLE = 'The Gradle tasks checked this project';
const TASKS_TASK = 'nitpickerJava';
const OWN_TASK = 'nitpickerAnswer';

export type Run = {
  readonly findings: readonly string[];
  readonly notes: readonly string[];
  readonly errors: readonly string[];
  readonly asked: readonly string[];
  readonly unusable?: string;
  readonly seconds: number;
  readonly megabytes: number;
};

type Measured = Pick<Run, 'asked' | 'seconds' | 'megabytes'>;

function lines(values: unknown, fields: readonly string[]): string[] {
  return listOf(values)
    .map((value) =>
      JSON.stringify(fields.map((field) => fieldOf(value, field))).replaceAll(RUN_FOLDER, ''),
    )
    .toSorted();
}

export const FINDING_FILES = [
  'findings.json',
  'new-findings.json',
  'held-findings.json',
  'resolved-findings.json',
  'changed-metrics.json',
] as const;

export type FindingFiles = Readonly<Partial<Record<(typeof FINDING_FILES)[number], string>>>;

const FINDING = ['tool', 'rule', 'path', 'identity', 'message', 'classification', 'location'];
const METRIC = ['tool', 'rule', 'path', 'identity', 'metric', 'baseValue', 'headValue'];
const COMPARED: Readonly<Record<(typeof FINDING_FILES)[number], readonly string[]>> = {
  'findings.json': FINDING,
  'new-findings.json': FINDING,
  'held-findings.json': FINDING,
  'resolved-findings.json': FINDING,
  'changed-metrics.json': METRIC,
};

function findingLines(files: FindingFiles): string[] {
  return FINDING_FILES.flatMap((name) => {
    const written = files[name];
    return written === undefined
      ? []
      : lines(JSON.parse(written), COMPARED[name]).map(
          (line) => `${name.slice(0, -'.json'.length)} ${line}`,
        );
  });
}

function summaryOf(result: string): unknown {
  try {
    return JSON.parse(result);
  } catch {
    return undefined;
  }
}

export function runOf(
  result: string,
  files: FindingFiles,
  { ended = 'exit code 0', ...measured }: Measured & { readonly ended?: string },
): Run {
  const summary = summaryOf(result);
  if (summary === undefined) {
    const unusable = `nitpicker printed no result (${ended})`;
    return { findings: [], notes: [], errors: [], unusable, ...measured };
  }
  const refused = fieldOf(summary, 'error');
  const idle = fieldOf(summary, 'noChanges') === true || fieldOf(summary, 'skippedAll') === true;
  return {
    findings: findingLines(files),
    notes: listOf(fieldOf(summary, 'notes')).map((note) => textOf(fieldOf(note, 'message'))),
    errors: [
      ...(typeof refused === 'string' ? [refused] : []),
      ...lines(fieldOf(summary, 'toolErrors'), ['tool', 'headline']),
    ],
    ...(idle ? { unusable: 'nitpicker found nothing to check' } : {}),
    ...measured,
  };
}

function missingFrom(left: readonly string[], right: readonly string[]): string[] {
  const spare = new Map<string, number>();
  for (const line of right) {
    spare.set(line, (spare.get(line) ?? 0) + 1);
  }
  return left.filter((line) => {
    const count = spare.get(line) ?? 0;
    spare.set(line, count - 1);
    return count <= 0;
  });
}

function differences(tasks: Run, own: Run): string[] {
  return (['findings', 'errors', 'notes'] as const).flatMap((kind) => [
    ...missingFrom(tasks[kind], own[kind]).map((line) => `${kind}, Gradle tasks only: ${line}`),
    ...missingFrom(own[kind], tasks[kind]).map((line) => `${kind}, own runner only: ${line}`),
  ]);
}

function measured(name: string, { findings, seconds, megabytes }: Run): string {
  return `${name}: ${String(findings.length)} findings, ${seconds.toFixed(1)} s, ${String(megabytes)} MB at most`;
}

function notComparable(tasks: Run, own: Run): string | undefined {
  const left = own.notes.find((note) => note.startsWith(LEFT_TO_GRADLE));
  if (left !== undefined) {
    return left;
  }
  if (tasks.unusable !== undefined || own.unusable !== undefined) {
    return tasks.unusable ?? own.unusable;
  }
  return tasks.errors.length > 0 && tasks.asked.length === 0 ? undefined : unproven(tasks, own);
}

function unproven(tasks: Run, own: Run): string | undefined {
  if (!tasks.asked.includes(TASKS_TASK)) {
    return 'The Gradle tasks never ran, so there is nothing to compare with';
  }
  if (!own.asked.includes(OWN_TASK)) {
    return 'The own runner never ran: it needs a Gradle project with the java preset';
  }
  return own.asked.includes(TASKS_TASK)
    ? 'The own run also used the Gradle tasks, for the base or a part of the project'
    : undefined;
}

/** What the two runs of one project say: 0 when they match, 1 when they differ, 2 when they compare nothing. */
export function comparison(tasks: Run, own: Run): { readonly text: string; readonly exit: number } {
  const header = [measured('Gradle tasks', tasks), measured('Own runner', own)];
  const reason = notComparable(tasks, own);
  if (reason !== undefined) {
    return { text: [...header, reason].join('\n'), exit: 2 };
  }
  const differing = differences(tasks, own);
  if (differing.length > 0) {
    return { text: [...header, ...differing].join('\n'), exit: 1 };
  }
  const failed = tasks.errors.length > 0;
  return {
    text: [
      ...header,
      failed ? 'Both runs failed the same way' : 'No differences',
      ...tasks.errors,
    ].join('\n'),
    exit: failed ? 2 : 0,
  };
}
