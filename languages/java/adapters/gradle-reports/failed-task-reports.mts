import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';

import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { textOf } from '../../../../shared/values/readers.mts';

type NotRunReports = {
  readonly blank?: Readonly<Record<string, string>>;
  readonly remove?: readonly string[];
  readonly unlessWritten?: Readonly<Record<string, string>>;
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
  nitpickerDetekt: { unlessWritten: { 'detekt.sarif': EMPTY_SARIF } },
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
  const sourceSet = `${textOf(engine[1]).toLowerCase()}${textOf(engine[2])}`;
  const report = sourceSet === 'main' ? 'checkstyle.xml' : `checkstyle-${sourceSet}.xml`;
  return { blank: { [report]: EMPTY_CHECKSTYLE } };
}

export function toolTaskKeepsProject(task: string): boolean {
  return notRunReportsOf(task) !== undefined;
}

export function markTasksNotRun(reportRoot: string, tasks: readonly string[]): void {
  for (const task of tasks) {
    const { blank = {}, remove = [], unlessWritten = {} } = notRunReportsOf(task) ?? {};
    mkdirSync(reportRoot, { recursive: true });
    for (const file of remove) {
      rmSync(insideFolder(reportRoot, file, 'The report'), { force: true });
    }
    for (const [file, content] of Object.entries(blank)) {
      writeFileSync(insideFolder(reportRoot, file, 'The report'), content);
    }
    for (const [file, content] of Object.entries(unlessWritten)) {
      const report = insideFolder(reportRoot, file, 'The report');
      if (!existsSync(report)) {
        writeFileSync(report, content);
      }
    }
  }
}
