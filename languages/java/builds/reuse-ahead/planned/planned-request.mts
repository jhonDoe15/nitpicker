import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { parsedJsonc } from '../../../../../shared/jsonc/jsonc.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { callUntyped } from '../../../adapters/typed/java-values.mts';
import { reportModuleProjects } from '../../project-wide.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { PLANNED_FILE, pollsWhile } from '../reuse-files.mts';
import { reuseRequest, REUSE_PART, reviewRequest } from '../reuse-request.mts';
import { hasManySources } from '../reuse-start.mts';

const PLAN_POLL_MS = 100;

type PlannedModule = {
  readonly key: string;
  readonly dir: string;
  readonly reportRoot: string | undefined;
  readonly manifest: Readonly<Record<string, unknown>>;
};

function readJson(file: string): unknown {
  const parsed = parsedJsonc(readFileSync(file, 'utf8'));
  return parsed.kind === 'json' ? parsed.value : undefined;
}

function awaitPlan(plan: string, folder: string): unknown {
  const supervisor = process.ppid;
  for (const milliseconds of pollsWhile(() => !existsSync(plan), PLAN_POLL_MS)) {
    if (process.ppid !== supervisor || !existsSync(folder)) {
      return [];
    }
    pause(milliseconds);
  }
  return readJson(plan);
}

function plannedModule(reportBase: string, entry: unknown): PlannedModule {
  const key = textOf(fieldOf(entry, 'key'));
  return {
    key,
    dir: textOf(fieldOf(entry, 'dir')),
    reportRoot: resolveInside(reportBase, key),
    manifest: fieldsOf(fieldOf(entry, 'manifest')),
  };
}

function plannedProjects(reportBase: string, plan: unknown): readonly unknown[] | undefined {
  const modules = listOf(plan)
    .map((entry) => plannedModule(reportBase, entry))
    .toSorted((left, right) => left.key.localeCompare(right.key));
  if (modules.length === 0 || modules.some(({ reportRoot }) => reportRoot === undefined)) {
    return undefined;
  }
  return listOf(callUntyped(reportModuleProjects, modules, 'root'));
}

function withPublished(plan: unknown, projects: readonly unknown[]): readonly unknown[] {
  const flags = new Map(
    listOf(plan).map((entry) => [
      textOf(fieldOf(entry, 'key')),
      fieldOf(fieldOf(entry, 'manifest'), 'published'),
    ]),
  );
  const ordered = [...flags.keys()].toSorted((left, right) => left.localeCompare(right));
  return projects.map((project, index) => ({
    ...fieldsOf(project),
    published: flags.get(ordered[index] ?? ''),
  }));
}

/**
 * The request a planned run computes: it waits for the module plan Gradle writes, then reads the
 * projects from it as `startGradleReuse` reads them from Gradle's report. Undefined when the plan
 * holds no module or too few sources, as `startGradleReuse` would skip the run.
 */
export function plannedRunRequest(folder: string): string | undefined {
  const planned = readJson(path.join(folder, PLANNED_FILE));
  if (planned === undefined) {
    return undefined;
  }
  const projectRoot = textOf(fieldOf(planned, 'projectRoot'));
  const plan = awaitPlan(textOf(fieldOf(planned, 'planFile')), folder);
  const projects = plannedProjects(textOf(fieldOf(planned, 'reportBase')), plan);
  if (projects === undefined || !hasManySources(projectRoot, projects)) {
    return undefined;
  }
  const inputs = {
    projects,
    kotlin: fieldOf(planned, 'kotlin') === true,
    policy: fieldsOf(fieldOf(planned, 'policy')),
  };
  return fieldOf(planned, 'part') === REUSE_PART
    ? reuseRequest(projectRoot, { ...inputs, projects: withPublished(plan, projects) })
    : reviewRequest(projectRoot, inputs);
}
