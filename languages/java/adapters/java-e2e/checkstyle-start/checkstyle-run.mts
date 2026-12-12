import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { collectJavaReport } from '../../java-diff.mts';
import type { BuildCommand, StartFolders, StartReport } from '../errorprone-start/start-run.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';

/** How one Checkstyle source set ran: `engine` when the engine read every file and Checkstyle never started. */
export type CheckstyleSet = { readonly name: string; readonly ran: 'engine' | 'checkstyle' };

/** What one default Java run left behind about Checkstyle. */
export type CheckstyleRun = {
  readonly sets: readonly CheckstyleSet[];
  readonly rows: readonly string[];
  readonly folders: readonly string[];
};

const FILE_LIST = 'files.txt';

function setDirectories(directory: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === FILE_LIST)
    .map((entry) => entry.parentPath)
    .filter((folder) => path.relative(directory, folder).includes('checkstyle'))
    .toSorted();
}

function setOf(directory: string): CheckstyleSet {
  const left = path.join(directory, 'left.txt');
  const onEngine =
    readFileSync(path.join(directory, FILE_LIST), 'utf8').trim() !== '' &&
    existsSync(left) &&
    readFileSync(left, 'utf8').trim() === '' &&
    existsSync(path.join(directory, 'checkstyle-engine.xml'));
  return { name: path.basename(directory), ran: onEngine ? 'engine' : 'checkstyle' };
}

function rowOf(finding: StartReport['findings'][number]): string {
  const at = ['line', 'column'].map((key) => textOf(fieldOf(finding.location, key) ?? 0)).join(':');
  return `${textOf(finding.rule)} ${textOf(finding.path)}:${at} ${textOf(finding.message)}`;
}

/**
 * Reads how each Checkstyle source set of a run ran (Maven writes its Checkstyle folders in the project, Gradle in
 * the report folder) and the sorted Checkstyle rows of its report.
 */
export function checkstyleRunOf(
  report: StartReport,
  { build, project, reportDirectory }: StartFolders,
): CheckstyleRun {
  return {
    sets: setDirectories('maven' in build ? project : reportDirectory).map(setOf),
    rows: report.findings
      .filter(({ tool }) => tool === 'checkstyle')
      .map(rowOf)
      .toSorted(),
    folders: [project, reportDirectory],
  };
}

/** A fixture to copy and the files, by path in the copy, to add to it. */
export type CheckstyleFixture = {
  readonly fixture: string;
  readonly added?: Readonly<Record<string, string>>;
};

/** Runs the default Java analysis on a copy of a fixture with `environment` and reads how Checkstyle ran. */
export function checkstyleRun(
  build: BuildCommand,
  { fixture, added = {} }: CheckstyleFixture,
  environment: NodeJS.ProcessEnv,
): CheckstyleRun {
  const project = mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-start-'));
  const reportDirectory = mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-start-reports-'));
  cpSync(fixture, project, { recursive: true });
  for (const [file, text] of Object.entries(added)) {
    mkdirSync(path.dirname(path.join(project, file)), { recursive: true });
    writeFileSync(path.join(project, file), text);
  }
  const report = collectJavaReport(project, { ...build, policy: {}, reportDirectory, environment });
  return checkstyleRunOf(report, { build, project, reportDirectory });
}

export function removeCheckstyleFolders(runs: readonly CheckstyleRun[]): void {
  for (const directory of runs.flatMap(({ folders }) => folders)) {
    rmSync(directory, { recursive: true, force: true });
  }
}
