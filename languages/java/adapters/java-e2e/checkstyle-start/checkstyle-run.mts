import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { collectJavaReport } from '../../java-diff.mts';
import type { BuildCommand, StartFolders, StartReport } from '../errorprone-start/start-run.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';

const CHECKSTYLE = 'checkstyle';

type CheckstyleSet = { readonly name: string; readonly ran: 'engine' | typeof CHECKSTYLE };

/** What one default Java run left behind about Checkstyle. */
export type CheckstyleRun = {
  readonly sets: readonly CheckstyleSet[];
  readonly rows: readonly string[];
  readonly notices: readonly string[];
  readonly folders: readonly string[];
};

const FILE_LIST = 'files.txt';

function setDirectories(directory: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === FILE_LIST)
    .map((entry) => entry.parentPath)
    .filter((folder) => path.relative(directory, folder).includes(CHECKSTYLE))
    .toSorted();
}

function noticesUnder(directory: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === 'engine-notice-checkstyle.json')
    .map((entry) => path.relative(directory, entry.parentPath))
    .toSorted();
}

function setOf(directory: string): CheckstyleSet {
  const left = path.join(directory, 'left.txt');
  const onEngine =
    readFileSync(path.join(directory, FILE_LIST), 'utf8').trim() !== '' &&
    existsSync(left) &&
    readFileSync(left, 'utf8').trim() === '' &&
    existsSync(path.join(directory, 'checkstyle-engine.xml'));
  return { name: path.basename(directory), ran: onEngine ? 'engine' : CHECKSTYLE };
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
  const folder = 'maven' in build ? project : reportDirectory;
  return {
    sets: setDirectories(folder).map(setOf),
    notices: noticesUnder(folder),
    rows: report.findings
      .filter(({ tool }) => tool === CHECKSTYLE)
      .map(rowOf)
      .toSorted(),
    folders: [project, reportDirectory],
  };
}

/** A fixture to copy and the files, by path in the copy, to add to it. */
export type CheckstyleFixture = {
  readonly fixture: string;
  readonly added?: Readonly<Record<string, string>>;
  readonly collect?: (project: string, options: CollectOptions) => StartReport;
};

type CollectOptions = Parameters<typeof collectJavaReport>[1];

/** Runs the default Java analysis on a copy of a fixture with `environment` and reads how Checkstyle ran. */
export function checkstyleRun(
  build: BuildCommand,
  { fixture, added = {}, collect = collectJavaReport }: CheckstyleFixture,
  environment: NodeJS.ProcessEnv,
): CheckstyleRun {
  const project = mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-start-'));
  const reportDirectory = mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-start-reports-'));
  cpSync(fixture, project, { recursive: true });
  for (const [file, text] of Object.entries(added)) {
    const target = resolveInside(project, file);
    if (target === undefined) {
      throw new Error(`The added file ${file} is outside the project`);
    }
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, text);
  }
  const report = collect(project, { ...build, policy: {}, reportDirectory, environment });
  return checkstyleRunOf(report, { build, project, reportDirectory });
}

export { removeFolders as removeCheckstyleFolders } from '../errorprone-start/start-run.mts';
