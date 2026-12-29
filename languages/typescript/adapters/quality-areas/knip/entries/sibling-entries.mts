import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { compareText } from '../../../../../../shared/paths/path-order.mts';
import { CODE_FILE } from '../../../../../../shared/patterns/file-patterns.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { SIBLING_IMPORTS_VARIABLE } from '../../../../../../shared/processes/sibling-imports/sibling-imports-folder.mts';
import { projectFilesUnder } from '../../../../../../shared/project-files/project-files.mts';
import { loadPackages } from '../../../../preset/unused-api/workspace/packages.mts';
import {
  enteredFiles,
  enteringPrefixesWith,
  pathMappingsOf,
} from './siblings/entering-imports.mts';
import {
  fixedTermsFor,
  gitFixedSearch,
  isInside,
  topDirectories,
} from './siblings/workspace/fixed-grep.mts';
import {
  SIBLING_TEST_FILE,
  classifyWorkspaceLines,
} from './siblings/workspace/line-classifier.mts';
import {
  type SiblingImports,
  type WorkspaceMember,
  type WorkspaceSearch,
  readWorkspaceSearch,
  writeWorkspaceSearch,
} from './siblings/workspace/workspace-cache.mts';

const CODE = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const SKIPPED = new Set(['node_modules', '.git', 'dist', 'build', 'coverage']);
const QUOTE = `["'\`]`;
const EMPTY_IMPORTS: SiblingImports = { subpaths: [], files: [] };

type Workspace = {
  readonly root: string;
  readonly siblings: readonly string[];
  readonly members: readonly WorkspaceMember[];
};

type SharedSearchOptions = {
  readonly cacheFolder: string;
  readonly environment: Environment | undefined;
};

function specifierPattern(name: string): RegExp {
  return new RegExp(`${QUOTE}${escapeRegExp(name)}/([^"'\`\\s]+)${QUOTE}`, 'gu');
}

function compareMembers(left: WorkspaceMember, right: WorkspaceMember): number {
  return compareText(left.dir, right.dir);
}

function importsFor(search: WorkspaceSearch, dir: string): SiblingImports {
  return search[dir] ?? EMPTY_IMPORTS;
}

function workspaceOf(
  projectRoot: string,
  packages: readonly WorkspaceMember[],
): Workspace | undefined {
  const ancestors = packages.filter(({ dir }) => isInside(projectRoot, dir));
  const root = ancestors.reduce<string | undefined>(
    (shortest, { dir }) =>
      shortest === undefined || dir.length < shortest.length ? dir : shortest,
    undefined,
  );
  if (root === undefined || root === projectRoot) {
    return undefined;
  }
  const siblings = packages
    .map(({ dir }) => dir)
    .filter((directory) => !(isInside(projectRoot, directory) || isInside(directory, projectRoot)));
  if (siblings.length === 0) {
    return undefined;
  }
  const members = packages.filter(({ dir }) => dir !== root).toSorted(compareMembers);
  return { root, siblings, members };
}

function aliasesByTargetFor(
  targets: readonly WorkspaceMember[],
  allMembers: readonly WorkspaceMember[],
): ReadonlyMap<string, readonly string[]> {
  const mappings = allMembers.map((member) => ({
    dir: member.dir,
    paths: pathMappingsOf(member.dir),
  }));
  return new Map(
    targets.map((target) => {
      const prefixes = new Set(
        mappings
          .filter(({ dir }) => !(isInside(target.dir, dir) || isInside(dir, target.dir)))
          .flatMap(({ paths }) => enteringPrefixesWith(target.dir, paths)),
      );
      return [target.dir, [...prefixes].toSorted(compareText)];
    }),
  );
}

function sharedGitImports(
  workspace: Workspace,
  own: WorkspaceMember,
  { cacheFolder, environment }: SharedSearchOptions,
): SiblingImports | undefined {
  const target = { folder: cacheFolder, workspaceRoot: workspace.root, members: workspace.members };
  const cached = readWorkspaceSearch(target);
  if (cached !== undefined) {
    return importsFor(cached, own.dir);
  }
  const aliasesByTarget = aliasesByTargetFor(workspace.members, workspace.members);
  const terms = fixedTermsFor(workspace.members, aliasesByTarget);
  const searchRoots = topDirectories(workspace.members.map(({ dir }) => dir));
  const lines = gitFixedSearch({ workspaceRoot: workspace.root, searchRoots, terms, environment });
  if (lines === undefined) {
    return undefined;
  }
  const search = classifyWorkspaceLines(
    {
      workspaceRoot: workspace.root,
      targets: workspace.members,
      allMembers: workspace.members,
      aliasesByTarget,
    },
    lines,
  );
  writeWorkspaceSearch(target, search);
  return importsFor(search, own.dir);
}

function singleGitImports(
  workspace: Workspace,
  own: WorkspaceMember,
  environment: Environment | undefined,
): SiblingImports | undefined {
  const targets = [own];
  const aliasesByTarget = aliasesByTargetFor(targets, workspace.members);
  const terms = fixedTermsFor(targets, aliasesByTarget);
  const lines = gitFixedSearch({
    workspaceRoot: workspace.root,
    searchRoots: topDirectories(workspace.siblings),
    terms,
    environment,
  });
  if (lines === undefined) {
    return undefined;
  }
  const search = classifyWorkspaceLines(
    { workspaceRoot: workspace.root, targets, allMembers: workspace.members, aliasesByTarget },
    lines,
  );
  return importsFor(search, own.dir);
}

function gitImports(
  workspace: Workspace,
  own: WorkspaceMember,
  environment: Environment | undefined,
): SiblingImports | undefined {
  const cacheFolder = environment?.[SIBLING_IMPORTS_VARIABLE];
  return cacheFolder !== undefined && cacheFolder !== ''
    ? sharedGitImports(workspace, own, { cacheFolder, environment })
    : singleGitImports(workspace, own, environment);
}

function scannedFiles(siblings: readonly string[]): string[] {
  return siblings.flatMap((directory) =>
    projectFilesUnder(directory, {
      includeIgnored: false,
      skipDirectory: (_absolute, entry) => SKIPPED.has(entry.name),
    }).filter((file) => {
      const relative = path.relative(directory, file).split(path.sep).join('/');
      return CODE_FILE.test(relative) && !SIBLING_TEST_FILE.test(relative);
    }),
  );
}

function importedSubpaths(files: readonly string[], name: string): readonly string[] {
  const pattern = specifierPattern(name);
  const subpaths = new Set<string>();
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    if (!text.includes(`${name}/`)) {
      continue;
    }
    for (const [, subpath = ''] of text.matchAll(pattern)) {
      subpaths.add(subpath);
    }
  }
  return [...subpaths];
}

function scannedImports({ siblings }: Workspace, name: string): SiblingImports {
  const files = scannedFiles(siblings);
  return { subpaths: importedSubpaths(files, name), files };
}

function entryGlobs(subpath: string, sourceRoots: readonly string[]): string[] {
  const clean = path.posix.normalize(subpath);
  if (clean.startsWith('..') || clean.includes('*')) {
    return [];
  }
  const bases = [
    clean,
    ...sourceRoots.filter((root) => root !== '.').map((root) => `${root}/${clean}`),
  ];
  return bases.flatMap((base) =>
    CODE_FILE.test(base) ? [base] : [`${base}.${CODE}`, `${base}/index.${CODE}`],
  );
}

export function siblingImportEntries(
  projectRoot: string,
  layout: { readonly excludedGlobs: readonly string[]; readonly sourceRoots: readonly string[] },
  environment?: Environment,
): string[] {
  const root = path.resolve(projectRoot);
  const { packages } = loadPackages(root, layout);
  const resolved = packages.map(({ dir, name }) => ({ dir: path.resolve(dir), name }));
  const own = resolved.find(({ dir }) => dir === root);
  const workspace = workspaceOf(root, resolved);
  if (own === undefined || workspace === undefined) {
    return [];
  }
  const { subpaths, files } =
    gitImports(workspace, own, environment) ?? scannedImports(workspace, own.name);
  return [
    ...subpaths.toSorted().flatMap((subpath) => entryGlobs(subpath, layout.sourceRoots)),
    ...enteredFiles(root, files).toSorted(),
  ];
}
