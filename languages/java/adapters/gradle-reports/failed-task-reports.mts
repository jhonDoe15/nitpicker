import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';

type NotRunReports = {
  readonly blank?: Readonly<Record<string, string>>;
  readonly remove?: readonly string[];
};

const EMPTY_SARIF = '{"version":"2.1.0","runs":[]}';
const EMPTY_CHECKSTYLE = '<checkstyle></checkstyle>';

function notRunReason(task: string): string {
  return `its Gradle task ${task} failed`;
}

const NOT_RUN_BY_TASK: Readonly<Record<string, NotRunReports>> = {
  nitpickerCpd: { remove: ['cpd.xml', 'cpd-failed.txt'] },
  nitpickerPmd: { blank: { 'pmd.sarif': EMPTY_SARIF } },
  nitpickerSpotbugs: { blank: { 'spotbugs.sarif': EMPTY_SARIF } },
  nitpickerFormat: { blank: { 'format.txt': '' } },
  nitpickerCheckstyleConfig: { blank: { 'checkstyle.xml': EMPTY_CHECKSTYLE } },
  nitpickerJacoco: { blank: { 'jacoco.xml': '<report name="no main classes"></report>' } },
  nitpickerErrorProne: {
    blank: { 'errorprone-skipped.txt': notRunReason('nitpickerErrorProne') },
  },
  nitpickerErrorProneEngine: {
    blank: { 'errorprone-skipped.txt': notRunReason('nitpickerErrorProneEngine') },
  },
  nitpickerStructure: { blank: { 'structure-skipped.txt': notRunReason('nitpickerStructure') } },
};

const CHECKSTYLE_ENGINE_TASK = /^nitpickerCheckstyle(\w)(\w*)Engine$/u;
function notRunReportsOf(task: string): NotRunReports | undefined {
  const engine = CHECKSTYLE_ENGINE_TASK.exec(task);
  if (engine === null) {
    return NOT_RUN_BY_TASK[task];
  }
  const sourceSet = `${(engine[1] ?? '').toLowerCase()}${engine[2] ?? ''}`;
  const report = sourceSet === 'main' ? 'checkstyle.xml' : `checkstyle-${sourceSet}.xml`;
  return { blank: { [report]: EMPTY_CHECKSTYLE } };
}

export function toolTaskKeepsProject(task: string): boolean {
  return notRunReportsOf(task) !== undefined;
}

function insideReportRoot(reportRoot: string, file: string): string {
  const base = path.resolve(reportRoot);
  const full = path.resolve(base, file);
  if (!full.startsWith(base + path.sep)) {
    throw new Error(`The report ${file} lies outside ${reportRoot}`);
  }
  return full;
}

export function markTasksNotRun(reportRoot: string, tasks: readonly string[]): void {
  for (const task of tasks) {
    const { blank = {}, remove = [] } = notRunReportsOf(task) ?? {};
    mkdirSync(reportRoot, { recursive: true });
    for (const file of remove) {
      rmSync(insideReportRoot(reportRoot, file), { force: true });
    }
    for (const [file, content] of Object.entries(blank)) {
      writeFileSync(insideReportRoot(reportRoot, file), content);
    }
  }
}
