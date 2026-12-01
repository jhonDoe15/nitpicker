import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';

// What a failed tool task leaves behind is replaced by what a tool that did not run leaves, so the
// readers see "not run" and the task's partial output is never read. A task missing from this
// map is one whose missing report some reader still throws on, so its project is skipped.
type NotRun = {
  readonly blank?: Readonly<Record<string, string>>;
  readonly remove?: readonly string[];
};

const EMPTY_SARIF = '{"version":"2.1.0","runs":[]}';
const NOT_RUN_REASON = (task: string): string => `its Gradle task ${task} failed`;

const NOT_RUN_BY_TASK: Readonly<Record<string, NotRun>> = {
  nitpickerCpd: { remove: ['cpd.xml', 'cpd-failed.txt'] },
  nitpickerPmd: { blank: { 'pmd.sarif': EMPTY_SARIF } },
  nitpickerSpotbugs: { blank: { 'spotbugs.sarif': EMPTY_SARIF } },
  nitpickerFormat: { blank: { 'format.txt': '' } },
  nitpickerCheckstyleConfig: { blank: { 'checkstyle.xml': '<checkstyle></checkstyle>' } },
  nitpickerJacoco: { blank: { 'jacoco.xml': '<report name="no main classes"></report>' } },
  nitpickerErrorProne: {
    blank: { 'errorprone-skipped.txt': NOT_RUN_REASON('nitpickerErrorProne') },
  },
  nitpickerStructure: { blank: { 'structure-skipped.txt': NOT_RUN_REASON('nitpickerStructure') } },
};

export function toolTaskKeepsProject(task: string): boolean {
  return Object.hasOwn(NOT_RUN_BY_TASK, task);
}

export function markTasksNotRun(reportRoot: string, tasks: readonly string[]): void {
  for (const task of tasks) {
    const { blank = {}, remove = [] } = NOT_RUN_BY_TASK[task] ?? {};
    mkdirSync(reportRoot, { recursive: true });
    for (const file of remove) {
      rmSync(path.join(reportRoot, file), { force: true });
    }
    for (const [file, content] of Object.entries(blank)) {
      writeFileSync(path.join(reportRoot, file), content);
    }
  }
}
