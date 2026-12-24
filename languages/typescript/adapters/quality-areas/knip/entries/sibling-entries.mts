import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { GIT_TIMEOUT_MS } from '../../../../../../shared/processes/deadlines.mts';
import { loadPackages } from '../../../../preset/unused-api/workspace/packages.mts';
import { projectFilesUnder } from '../typed/entry-views.mts';
import { CODE_FILE } from '../../../../../../shared/patterns/file-patterns.mts';

const CODE = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const TEST_FILE =
  /(?:^|\/)(?:__tests__|__mocks__|tests?|e2e)\/|\.(?:test|spec|stories|story)\.[^/]+$/u;
const SKIPPED = new Set(['node_modules', '.git', 'dist', 'build', 'coverage']);
const MAX_BUFFER = Number.POSITIVE_INFINITY;

type Workspace = { readonly root: string; readonly siblings: readonly string[] };

function isInside(inner: string, outer: string): boolean {
  return inner === outer || inner.startsWith(`${outer}${path.sep}`);
}

const QUOTE = `["'\`]`;

function specifierPattern(name: string): RegExp {
  return new RegExp(`${QUOTE}${escapeRegExp(name)}/([^"'\`\\s]+)${QUOTE}`, 'gu');
}

function workspaceOf(projectRoot: string, directories: readonly string[]): Workspace | undefined {
  const ancestors = directories.filter((directory) => isInside(projectRoot, directory));
  const root = ancestors.reduce<string | undefined>(
    (shortest, directory) =>
      shortest === undefined || directory.length < shortest.length ? directory : shortest,
    undefined,
  );
  if (root === undefined || root === projectRoot) {
    return undefined;
  }
  const siblings = directories.filter(
    (directory) => !(isInside(projectRoot, directory) || isInside(directory, projectRoot)),
  );
  return siblings.length === 0 ? undefined : { root, siblings };
}

function gitSubpaths(workspace: Workspace, name: string): Set<string> | undefined {
  const result = spawnSync(
    'git',
    [
      'grep',
      '-I',
      '-z',
      '-o',
      '-E',
      `${QUOTE}${escapeRegExp(name)}/[^"'\`[:space:]]+${QUOTE}`,
      '--',
      ...workspace.siblings.map((directory) => path.relative(workspace.root, directory)),
    ],
    { cwd: workspace.root, encoding: 'utf8', maxBuffer: MAX_BUFFER, timeout: GIT_TIMEOUT_MS },
  );
  if (result.error !== undefined || (result.status !== 0 && result.status !== 1)) {
    return undefined;
  }
  const pattern = specifierPattern(name);
  return new Set(
    result.stdout.split('\n').flatMap((line) => {
      const split = line.indexOf('\0');
      const file = line.slice(0, split);
      if (split < 0 || !CODE_FILE.test(file) || TEST_FILE.test(file)) {
        return [];
      }
      return [...line.slice(split + 1).matchAll(pattern)].map(([, subpath = '']) => subpath);
    }),
  );
}

function scannedFiles(siblings: readonly string[]): string[] {
  return siblings.flatMap((directory) =>
    projectFilesUnder(directory, {
      includeIgnored: false,
      skipDirectory: (_absolute, entry) => SKIPPED.has(entry.name),
    }).filter((file) => {
      const relative = path.relative(directory, file).split(path.sep).join('/');
      return CODE_FILE.test(relative) && !TEST_FILE.test(relative);
    }),
  );
}

function importedSubpaths(files: readonly string[], name: string): Set<string> {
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
  return subpaths;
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
): string[] {
  const root = path.resolve(projectRoot);
  const { packages } = loadPackages(root, layout);
  const own = packages.find(({ dir }) => path.resolve(dir) === root);
  const workspace = workspaceOf(
    root,
    packages.map(({ dir }) => path.resolve(dir)),
  );
  if (own === undefined || workspace === undefined) {
    return [];
  }
  const subpaths =
    gitSubpaths(workspace, own.name) ??
    importedSubpaths(scannedFiles(workspace.siblings), own.name);
  return [...subpaths].toSorted().flatMap((subpath) => entryGlobs(subpath, layout.sourceRoots));
}
