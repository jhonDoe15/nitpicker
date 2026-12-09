import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { collectJavaReport } from '../../java-diff.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';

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

function rowOf(finding: {
  rule?: unknown;
  path?: unknown;
  location?: unknown;
  message?: unknown;
}): string {
  const line = textOf(fieldOf(finding.location, 'line'));
  return `${textOf(finding.rule)} ${textOf(finding.path)}:${line} ${textOf(finding.message)}`;
}

/** The plan of each source set the run's Error Prone step wrote: `none`, `narrowed` or `whole`. */
export function planKinds(run: StartRun): unknown[] {
  return run.plans.map((plan) => fieldOf(plan, 'plan'));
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
  const report = collectJavaReport(project, { ...build, policy: {}, reportDirectory, environment });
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

export function removeFolders(runs: readonly StartRun[]): void {
  for (const directory of runs.flatMap(({ folders }) => folders)) {
    rmSync(directory, { recursive: true, force: true });
  }
}
