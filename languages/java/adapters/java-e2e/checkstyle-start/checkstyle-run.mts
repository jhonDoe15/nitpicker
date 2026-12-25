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
import {
  removeFolders,
  type BuildCommand,
  type StartFolders,
  type StartReport,
} from '../errorprone-start/start-run.mts';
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
  readonly policy?: Readonly<Record<string, unknown>>;
};

type CollectOptions = Parameters<typeof collectJavaReport>[1];

const PROJECT_FILTERS = [
  '<module name="Checker">',
  '  <module name="SuppressionFilter">',
  `    <property name="file" value="\${config_loc}/suppressions.xml"/>`,
  '  </module>',
];

const SUPPRESSIONS = [
  '<!DOCTYPE suppressions PUBLIC "-//Checkstyle//DTD SuppressionFilter Configuration 1.2//EN"',
  '  "https://checkstyle.org/dtds/suppressions_1_2.dtd">',
];

/** A fixture whose own Checkstyle config suppresses the check in every file and adds the modules. */
export function withProjectConfig(
  fixture: CheckstyleFixture,
  suppressed: string,
  modules: readonly string[],
): CheckstyleFixture {
  const added = modules.map((name) => `    <module name="${name}"/>`);
  const config = [...PROJECT_FILTERS, '  <module name="TreeWalker">', ...added, '  </module>'];
  const suppress = `<suppress files="." checks="${suppressed}"/>`;
  return {
    ...fixture,
    added: {
      ...fixture.added,
      'config/checkstyle/checkstyle.xml': [...config, '</module>', ''].join('\n'),
      'config/checkstyle/suppressions.xml': [
        ...SUPPRESSIONS,
        `<suppressions>${suppress}</suppressions>`,
        '',
      ].join('\n'),
    },
    policy: { toolPrecedence: { checkstyle: ['project', 'nitpicker'] } },
  };
}

/** Runs the default Java analysis on a copy of a fixture with `environment` and reads how Checkstyle ran. */
export function checkstyleRun(
  build: BuildCommand,
  { fixture, added = {}, collect = collectJavaReport, policy = {} }: CheckstyleFixture,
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
  try {
    const report = collect(project, { ...build, policy, reportDirectory, environment });
    return checkstyleRunOf(report, { build, project, reportDirectory });
  } catch (error) {
    removeFolders([{ folders: [project, reportDirectory] }]);
    throw error;
  }
}

export { removeFolders as removeCheckstyleFolders };
