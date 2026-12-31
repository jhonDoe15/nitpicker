import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { collectJavaReport } from '../../java-diff.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import {
  NO_ENGINE_REASON,
  engineNoticeMessage,
} from '../../../../../shared/engine/notices/engine-notices.mts';

/** The build tool to run, by its command: `{ gradle }` or `{ maven }`. */
export type BuildCommand = { readonly gradle: string } | { readonly maven: string };

/** What one default Java run left behind about Error Prone. */
export type StartRun = {
  readonly plans: readonly unknown[];
  readonly reports: readonly unknown[];
  readonly rows: readonly string[];
  readonly notes: readonly string[];
  readonly folders: readonly string[];
};

function filesNamed(directory: string, name: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === name)
    .map((entry) => path.join(entry.parentPath, entry.name))
    .toSorted();
}

function readEach(files: readonly string[]): unknown[] {
  return files.map((file) => parseJson(readFileSync(file, 'utf8')));
}

type ReportedFinding = {
  readonly tool: string;
  readonly rule?: unknown;
  readonly path?: unknown;
  readonly location?: unknown;
  readonly message?: unknown;
};

/** The part of a Java run's report a start run reads. */
export type StartReport = {
  readonly findings: readonly ReportedFinding[];
  readonly runNotes?: readonly { readonly message: string }[] | undefined;
};

/** Where a start run copied the fixture and wrote its reports. */
export type StartFolders = {
  readonly build: BuildCommand;
  readonly project: string;
  readonly reportDirectory: string;
};

function rowOf(finding: ReportedFinding): string {
  const line = textOf(fieldOf(finding.location, 'line'));
  return `${textOf(finding.rule)} ${textOf(finding.path)}:${line} ${textOf(finding.message)}`;
}

/** The plan of each source set the run's Error Prone step wrote: `none`, `narrowed` or `whole`. */
export function planKinds(run: StartRun): unknown[] {
  return run.plans.map((plan) => fieldOf(plan, 'plan'));
}

/**
 * Reads the Error Prone plans and reports a run wrote (Maven writes them in the project, Gradle in the report
 * folder), and the Error Prone rows and run notes of its report.
 */
export function startRunOf(
  report: StartReport,
  { build, project, reportDirectory }: StartFolders,
): StartRun {
  const reports = 'maven' in build ? project : reportDirectory;
  return {
    plans: readEach(filesNamed(reports, 'errorprone-plan.json')).flatMap((plan) => listOf(plan)),
    reports: readEach(filesNamed(reports, 'errorprone.json')),
    rows: report.findings
      .filter(({ tool }) => tool === 'errorprone')
      .map(rowOf)
      .toSorted(),
    notes: (report.runNotes ?? []).map(({ message }) => message),
    folders: [project, reportDirectory],
  };
}

/**
 * Runs the default Java analysis on a copy of `fixture` with `environment` and reads the Error Prone plans, reports,
 * rows and run notes. `folders` names the temporary folders it made, for `removeFolders`.
 */
export function errorProneRun(
  build: BuildCommand,
  fixture: string,
  environment: NodeJS.ProcessEnv,
): StartRun {
  const project = mkdtempSync(path.join(tmpdir(), 'nitpicker-errorprone-start-'));
  const reportDirectory = mkdtempSync(path.join(tmpdir(), 'nitpicker-errorprone-start-reports-'));
  cpSync(fixture, project, { recursive: true });
  const report = collectJavaReport(project, {
    ...build,
    policy: {},
    reportDirectory,
    environment,
    resolveOverlaps: (reported) => reported,
  });
  return startRunOf(report, { build, project, reportDirectory });
}

export function removeFolders(runs: readonly Pick<StartRun, 'folders'>[]): void {
  for (const directory of runs.flatMap(({ folders }) => folders)) {
    rmSync(directory, { recursive: true, force: true });
  }
}

const ENGINE_DEPARTURES: readonly RegExp[] = [
  /^InterruptedExceptionSwallowed \S+ This method can throw InterruptedException but declares that it throws /u,
];

export function withoutEngineDepartures(rows: readonly string[]): string[] {
  return rows.filter((row) => !ENGINE_DEPARTURES.some((departure) => departure.test(row)));
}

export function engineOffNotice(unchecked: string, label = ''): string {
  return engineNoticeMessage({
    step: '',
    tool: '',
    unchecked,
    label,
    ...(label === '' ? { advice: 'Install or fix the engine to check them.' } : {}),
    reason: NO_ENGINE_REASON,
    failed: false,
  });
}

export const DESIGN_ENGINE_NOTICES: readonly string[] = [
  engineOffNotice('The design rules'),
  engineOffNotice("nitpicker's Java and Kotlin source rules that run on the engine"),
  engineOffNotice('The check for copied code', 'jscpd'),
  engineOffNotice(
    'One condition on a Java type, or one conversion between two types, written again',
    'the check for conditions and conversions written again',
  ),
  engineOffNotice('The shallow-module rule', 'another check'),
  engineOffNotice(
    [
      'Regexes, lists and schema types written twice, second libraries, copies of library functions,',
      'repeated hook logic, repeated blocks, conflicting defaults and unread settings',
    ].join(' '),
    'the check for restated formats, lists and schemas, libraries, hook logic, repeated blocks, defaults and unread settings',
  ),
];

export function byErrorProne(notes: readonly string[]): [string[], string[]] {
  return [
    notes.filter((note) => note.startsWith('Error Prone ')),
    notes.filter((note) => !note.startsWith('Error Prone ')),
  ];
}
