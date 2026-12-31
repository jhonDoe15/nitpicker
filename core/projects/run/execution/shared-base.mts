import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import { isInside } from '../../discovery/repository-files.mts';
import { runRows } from './parallel-rows.mts';
import { sharedCheckout, sharedWorktreeOf, withSharedHead } from './shared-head.mts';
import type { PlanProject, ProjectRow } from '../../project-types.mts';
import type { RunContext } from './project-rows.mts';
import { DESCRIPTORS } from '../../../languages/descriptors.mts';
import { typescriptRuntime } from '../../../languages/typescript-runtime.mts';

const { hasGradleSettings, includedBuilds } = DESCRIPTORS.java.discovery;

const hasSettings: (directory: string) => boolean = hasGradleSettings;
const includedOf: (directory: string) => readonly string[] = includedBuilds;
const dependencyManifests: ReadonlySet<string> = new Set<string>(
  typescriptRuntime.DEPENDENCY_MANIFESTS,
);
const GRADLE_SCRIPTS = ['build.gradle', 'build.gradle.kts'];

function insideEnclosingBuild({ absolute }: PlanProject): boolean {
  function outside(relative: string): string {
    return `${relative} leaves ${absolute}`;
  }
  const gradle = GRADLE_SCRIPTS.some((name) =>
    existsSync(containedPath(absolute, name, { outside })),
  );
  return gradle && !hasSettings(absolute);
}

function buildsOutside({ absolute }: PlanProject): boolean {
  return includedOf(absolute).some((written) => {
    const folder = path.posix.normalize(written.replaceAll('\\', '/'));
    return folder.startsWith('..') || path.isAbsolute(written);
  });
}

function inOwnRepository({ absolute, repoPath }: PlanProject): boolean {
  let folder = absolute;
  return repoPath.split('/').some(() => {
    const isOwn = existsSync(path.join(folder, '.git'));
    folder = path.dirname(folder);
    return isOwn;
  });
}

/** A link can lead into another repository, or to a folder the checkout holds elsewhere. */
function reachedByLink({ absolute, repoPath }: PlanProject): boolean {
  const root = path.resolve(absolute, path.relative(repoPath, '.'));
  return realpathSync(absolute) !== path.join(realpathSync(root), repoPath);
}

function sharesNoCheckout(project: PlanProject): boolean {
  return [insideEnclosingBuild, buildsOutside, inOwnRepository, reachedByLink].some((apart) =>
    apart(project),
  );
}

function changesDependencies(changed: readonly string[]): boolean {
  return changed.some((file) => dependencyManifests.has(path.posix.basename(file)));
}

function holdsAnother(project: PlanProject, others: readonly PlanProject[]): boolean {
  return others.some((other) => other !== project && isInside(other.repoPath, project.repoPath));
}

export function sharingProjects(
  rows: readonly ProjectRow[],
  changed: readonly string[],
): readonly PlanProject[] {
  if (changesDependencies(changed)) {
    return [];
  }
  const selected = rows.filter(({ selection }) => selection.selected).map(({ project }) => project);
  const apart = selected.filter(
    (project) => !(holdsAnother(project, selected) || sharesNoCheckout(project)),
  );
  return apart.length < 2 ? [] : apart;
}

function withSharedBase(
  rows: readonly ProjectRow[],
  context: RunContext,
  repositoryRoot: string,
): readonly ProjectRow[] | Promise<readonly ProjectRow[]> {
  const commitSha = context.comparison.resolved?.mergeBaseSha;
  const sharers = sharingProjects(rows, context.comparison.changed);
  if (context.cli.options.all || commitSha === undefined || sharers.length === 0) {
    return runRows(rows, context);
  }
  return sharedCheckout({ repositoryRoot, commitSha, directoryName: 'base' }, context, (added) =>
    runRows(rows, {
      ...context,
      sharedBase: sharedWorktreeOf(added, { repositoryRoot, commitSha }, sharers),
    }),
  );
}

export function runRowsWithSharedBase(
  rows: readonly ProjectRow[],
  context: RunContext,
  repositoryRoot: string,
): readonly ProjectRow[] | Promise<readonly ProjectRow[]> {
  const sharers = sharingProjects(rows, []);
  return withSharedHead({ repositoryRoot, sharers }, context, (shared) =>
    withSharedBase(rows, shared, repositoryRoot),
  );
}
