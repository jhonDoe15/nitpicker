import path from 'node:path';
import { joinRepositoryPath, repositoryPath } from '../paths.mts';
import { runGit, GitCommandError } from '../repository/command.mts';
import { readRepositoryChanges, type RepositoryChanges } from './changes.mts';
import { scopeMoves, scopeTouched, type ScopedMoves } from './renames.mts';

export type ProjectRequest = {
  readonly repositoryRoot: string;
  readonly mergeBaseSha: string;
  readonly headSha: string;
  readonly projectRelativePath: string;
  readonly baseProjectRelativePath?: string | undefined;
  readonly changes?: RepositoryChanges | undefined;
};

const PROJECT_MARKERS = [
  'nitpicker.config.json',
  'package.json',
  'Cargo.toml',
  'pyproject.toml',
  'go.mod',
  'pom.xml',
  'build.gradle',
  'build.gradle.kts',
];

export function resolveBaseProjectPath({
  repositoryRoot,
  mergeBaseSha,
  headSha,
  projectRelativePath,
  changes = readRepositoryChanges({ repositoryRoot, mergeBaseSha, headSha }),
}: Omit<ProjectRequest, 'baseProjectRelativePath'>): string {
  const headProject = repositoryPath(projectRelativePath);
  const markers = PROJECT_MARKERS.map((marker) => joinRepositoryPath(headProject, marker));
  if (!markers.some((marker) => changes.touched.has(marker))) {
    return projectRelativePath;
  }
  const baseLocations = markers
    .filter((headMarker) => existsInCommit(repositoryRoot, headSha, headMarker))
    .map((headMarker) =>
      locateMarkerInBase({
        repositoryRoot,
        mergeBaseSha,
        headMarker,
        projectRelativePath,
        changes,
      }),
    );
  return baseLocations.find((location) => location !== undefined) ?? projectRelativePath;
}

function locateMarkerInBase({
  repositoryRoot,
  mergeBaseSha,
  headMarker,
  projectRelativePath,
  changes,
}: {
  readonly repositoryRoot: string;
  readonly mergeBaseSha: string;
  readonly headMarker: string;
  readonly projectRelativePath: string;
  readonly changes: RepositoryChanges;
}): string | undefined {
  if (existsInCommit(repositoryRoot, mergeBaseSha, headMarker)) {
    return projectRelativePath;
  }
  const moved = changes.renames.find(([, newPath]) => newPath === headMarker);
  return moved === undefined ? undefined : path.posix.dirname(moved[0]);
}

function existsInCommit(
  repositoryRoot: string,
  sha: string,
  repositoryRelativePath: string,
): boolean {
  try {
    runGit(repositoryRoot, ['cat-file', '-e', `${sha}:${repositoryRelativePath}`]);
    return true;
  } catch (error) {
    if (error instanceof GitCommandError) {
      return false;
    }
    throw error;
  }
}

export function readProjectMoves({
  repositoryRoot,
  mergeBaseSha,
  headSha,
  projectRelativePath,
  baseProjectRelativePath = projectRelativePath,
  changes = readRepositoryChanges({ repositoryRoot, mergeBaseSha, headSha }),
}: ProjectRequest): ScopedMoves {
  return scopeMoves({
    changes,
    baseProjectPath: repositoryPath(baseProjectRelativePath),
    headProjectPath: repositoryPath(projectRelativePath),
  });
}

export function readTouchedPaths({
  repositoryRoot,
  mergeBaseSha,
  headSha,
  projectRelativePath,
  baseProjectRelativePath = projectRelativePath,
  changes = readRepositoryChanges({ repositoryRoot, mergeBaseSha, headSha }),
}: ProjectRequest): Set<string> {
  return scopeTouched(changes.touched, {
    baseProjectPath: repositoryPath(baseProjectRelativePath),
    headProjectPath: repositoryPath(projectRelativePath),
  });
}

export function readRenameMap(options: ProjectRequest): Map<string, string> {
  return readProjectMoves(options).files;
}
