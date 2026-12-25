import { MODULE_BUILD_FAILED_RULE as SHARED_MODULE_BUILD_FAILED_RULE } from '../../../../../shared/rules/finding-parts.mts';
import { toolTaskKeepsProject } from '../../gradle-reports/failed-task-reports.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

export type FailedToolTask = {
  readonly project: string;
  readonly task: string;
  readonly reason: string;
};
export type FailedToolTasks = {
  readonly tasks: readonly FailedToolTask[];
  readonly error: unknown;
  readonly stoppedAfterMinutes?: number | undefined;
};
export type FailedToolRecord = {
  current(): FailedToolTasks;
  noteTasks(found: FailedBuild): boolean;
  noteStopped(error: unknown): boolean;
};
type FailedBuild = { readonly output: string; readonly error: unknown };
export type SkippedModule = { readonly path: string; readonly dir: string };

const MODULE_BUILD_FAILED_RULE: string = SHARED_MODULE_BUILD_FAILED_RULE;
const WENT_WRONG = /\* What went wrong:\n(?<first>[^\n]*)(?<rest>(?:\n(?:> | {2})[^\n]*)*)/gu;
const CONFIGURATION_PROBLEM =
  '(?:A problem was|Some problems were) found with the configuration of';
const FAILED_TOOL_TASK = new RegExp(
  String.raw`^(?:Execution failed for|${CONFIGURATION_PROBLEM}) task '(?<project>(?::[\w.-]+)*):(?<task>nitpicker\w+)'`,
  'u',
);
const VALIDATION_REASON = /^Reason:\s*/u;
const GRADLE_WORKER_FAILURE_LINE = 'A failure occurred while executing NitpickerToolWork';
const ROOT_PROJECT = ':';
const MAX_REASON_LENGTH = 600;
const MAX_NAMED_PROJECTS = 10;
const DEADLINE_IDENTITY = 'deadline';
const GRADLE_TOOL = 'gradle';
const TOOL_ERROR = 'tool-error';

function reasonOf(first: string, rest: string): string {
  const configuration = !first.startsWith('Execution failed for');
  const lines = rest
    .split('\n')
    .map((line) => line.trim().replace(/^>\s*/u, ''))
    .filter((line) => line !== '' && line !== GRADLE_WORKER_FAILURE_LINE);
  const validation = configuration ? lines.filter((line) => VALIDATION_REASON.test(line)) : [];
  const detail = (
    validation.length > 0 ? validation.map((line) => line.replace(VALIDATION_REASON, '')) : lines
  ).join(' ');
  const reason = detail === '' ? first : detail;
  const characters = Array.from(reason);
  return characters.length > MAX_REASON_LENGTH
    ? `${characters.slice(0, MAX_REASON_LENGTH).join('')}...`
    : reason;
}

export function failedToolTasks(output: string): FailedToolTask[] | undefined {
  const problems = [...output.replaceAll('\r\n', '\n').matchAll(WENT_WRONG)];
  const tasks = problems.flatMap(({ groups }) => {
    const first = present(groups?.['first']);
    const found = FAILED_TOOL_TASK.exec(first)?.groups;
    return found === undefined
      ? []
      : [
          {
            project: present(found['project']) || ROOT_PROJECT,
            task: present(found['task']),
            reason: reasonOf(first, present(groups?.['rest'])),
          },
        ];
  });
  return problems.length > 0 && tasks.length === problems.length ? tasks : undefined;
}

function taskKey({ project, task }: FailedToolTask): string {
  return JSON.stringify([project, task]);
}

function withFailedTasks(
  noted: FailedToolTasks,
  { output, error }: FailedBuild,
): FailedToolTasks | undefined {
  const tasks = failedToolTasks(output);
  if (tasks === undefined) {
    return undefined;
  }
  const known = new Set(noted.tasks.map(taskKey));
  const added = tasks.filter((task) => !known.has(taskKey(task)));
  return { ...noted, tasks: noted.tasks.concat(added), error: noted.error ?? error };
}

function withStoppedBuild(noted: FailedToolTasks, error: unknown): FailedToolTasks | undefined {
  const minutes = fieldOf(fieldOf(error, 'timedOut'), 'minutes');
  return typeof minutes === 'number'
    ? { ...noted, stoppedAfterMinutes: minutes, error: noted.error ?? error }
    : undefined;
}

export function failedToolRecord(): FailedToolRecord {
  let noted: FailedToolTasks = { tasks: [], error: undefined };
  function keep(next: FailedToolTasks | undefined): boolean {
    noted = next ?? noted;
    return next !== undefined;
  }
  return {
    current: () => noted,
    noteTasks: (found) => keep(withFailedTasks(noted, found)),
    noteStopped: (error) => keep(withStoppedBuild(noted, error)),
  };
}

function skipsProject({ task }: FailedToolTask): boolean {
  return !toolTaskKeepsProject(task);
}

export function failedTasksByProject(
  noted: FailedToolTasks,
): ReadonlyMap<string, readonly string[]> {
  const kept = noted.tasks.filter((failed) => !skipsProject(failed));
  return new Map(
    [...Map.groupBy(kept, ({ project }) => project)].map(([project, failed]) => [
      project,
      failed.map(({ task }) => task),
    ]),
  );
}

export function failedProjects(noted: FailedToolTasks): ReadonlySet<string> {
  return new Set(noted.tasks.filter(skipsProject).map(({ project }) => project));
}

export function keptModuleFindings(
  modules: readonly SkippedModule[],
  { tasks }: FailedToolTasks,
): JavaFinding[] {
  const moduleAt = new Map(modules.map((module) => [module.path, module]));
  return tasks
    .filter((task) => !skipsProject(task))
    .flatMap(({ project, task, reason }) => {
      const module = moduleAt.get(project);
      return module === undefined
        ? []
        : [
            {
              tool: GRADLE_TOOL,
              rule: MODULE_BUILD_FAILED_RULE,
              path: module.dir === '' ? '.' : module.dir,
              identity: `${MODULE_BUILD_FAILED_RULE}:${project}:${task}`,
              message:
                `The nitpicker task ${task} failed in Gradle project ${project}, so its findings are ` +
                `missing; the project's other checks ran. Gradle: ${reason}`,
              classification: TOOL_ERROR,
            },
          ];
    });
}

function stoppedBuildFinding(skipped: readonly SkippedModule[], minutes: number): JavaFinding {
  const named = skipped.slice(0, MAX_NAMED_PROJECTS).map(({ path: project }) => project);
  const more = skipped.length - named.length;
  return {
    tool: GRADLE_TOOL,
    rule: MODULE_BUILD_FAILED_RULE,
    path: '.',
    identity: `${MODULE_BUILD_FAILED_RULE}:${DEADLINE_IDENTITY}`,
    message:
      `Gradle was stopped at its ${String(minutes)}-minute deadline before the checks of ` +
      `${String(skipped.length)} Gradle projects finished (${named.join(', ')}` +
      `${more > 0 ? ` and ${String(more)} more` : ''}); the projects that finished were checked. ` +
      'Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
    classification: TOOL_ERROR,
  };
}

export function skippedModuleFindings(
  skipped: readonly SkippedModule[],
  { tasks, stoppedAfterMinutes }: FailedToolTasks,
): JavaFinding[] {
  if (stoppedAfterMinutes !== undefined && skipped.length > 0) {
    return [stoppedBuildFinding(skipped, stoppedAfterMinutes)];
  }
  const failedNames = [...new Set(tasks.map(({ project }) => project))].join(', ');
  const tasksOf = Map.groupBy(tasks, (task) => task.project);
  return skipped.map(({ path: project, dir }) => {
    const own = tasksOf.get(project) ?? [];
    const cause =
      own.length === 0
        ? `it was not checked because a project it depends on failed (${failedNames})`
        : own.map(({ task, reason }) => `${task} failed: ${reason}`).join('; ');
    return {
      tool: GRADLE_TOOL,
      rule: MODULE_BUILD_FAILED_RULE,
      path: dir === '' ? '.' : dir,
      identity: `${MODULE_BUILD_FAILED_RULE}:${project}`,
      message:
        `A nitpicker tool task failed in Gradle project ${project}, so its checks did not run; ` +
        `the other projects were checked. Gradle: ${cause}`,
      classification: TOOL_ERROR,
    };
  });
}
