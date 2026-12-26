import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { parsedJsonc } from '../../../../../shared/jsonc/jsonc.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { javaManifestOf, type ProjectReport } from '../../typed/java-manifest.mts';
import type { ReportProject } from '../../typed/project-wide-views.mts';
import { reportModuleProjects } from '../../project-wide.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { PLANNED_FILE, pollsWhile } from '../reuse-files.mts';
import { reuseRequest, REUSE_PART, reviewRequest } from '../reuse-request.mts';
import { hasManySources } from '../reuse-start.mts';

const PLAN_POLL_MS = 100;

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

function plannedModules(reportBase: string, plan: unknown): readonly ProjectReport[] | undefined {
  const entries = listOf(plan);
  const modules = entries.flatMap((entry) => {
    const key = textOf(fieldOf(entry, 'key'));
    const reportRoot = resolveInside(reportBase, key);
    const manifest = javaManifestOf(fieldOf(entry, 'manifest'));
    return reportRoot === undefined
      ? []
      : [{ key, dir: textOf(fieldOf(entry, 'dir')), reportRoot, manifest }];
  });
  return modules.length === 0 || modules.length < entries.length
    ? undefined
    : modules.toSorted((left, right) => left.key.localeCompare(right.key));
}

function withPublished(plan: unknown, projects: readonly ReportProject[]): ReportProject[] {
  const published = listOf(plan)
    .map((entry) => ({
      key: textOf(fieldOf(entry, 'key')),
      published: fieldOf(fieldOf(entry, 'manifest'), 'published'),
    }))
    .toSorted((left, right) => left.key.localeCompare(right.key));
  return projects.map((project, index) => ({
    ...project,
    published: published[index]?.published,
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
  const modules = plannedModules(textOf(fieldOf(planned, 'reportBase')), plan);
  const projects = modules === undefined ? [] : reportModuleProjects(modules, 'root');
  if (projects.length === 0 || !hasManySources(projectRoot, projects)) {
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
