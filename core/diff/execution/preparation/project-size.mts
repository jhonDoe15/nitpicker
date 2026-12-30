import { spawnSync } from 'node:child_process';
import { readdirSync, type Dirent } from 'node:fs';
import path from 'node:path';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { cachedValue } from '../../../../shared/values/caching/cached-value.mts';
import { GIT_OUTPUT_LIMIT_BYTES, GIT_TIMEOUT_MS } from '../../../../shared/processes/deadlines.mts';
import { countListedFiles } from '../../../../shared/project-files/project-files.mts';
import { posixRelative } from '../../../../shared/project-files/tree-walk.mts';

type CountedRoots = (liveProjectRoot: string) => readonly string[];

type PathTest = (relative: string) => boolean;

type FileTest = (name: string, relative: string) => boolean;

type SizeScale = {
  readonly perThousandFiles: number;
  readonly extensions: readonly string[];
  readonly isExcluded?: PathTest | undefined;
  readonly roots?: CountedRoots | undefined;
};

type ModuleScale = { readonly perModuleMs: number; readonly moduleFiles: readonly string[] };

export type FileCounter = (
  root: string,
  extensions: readonly string[],
  isExcluded?: PathTest,
) => number;

const FILES_PER_STEP = 1000;

function isCountedRoots(value: unknown): value is CountedRoots {
  return typeof value === 'function';
}

function countedRootsOf(value: unknown): CountedRoots | undefined {
  return isCountedRoots(value) ? value : undefined;
}

function isPathTest(value: unknown): value is PathTest {
  return typeof value === 'function';
}

function sizeScaleOf(analyzer: unknown, field: string, amountKey: string): SizeScale | undefined {
  const scale = fieldOf(analyzer, field);
  const perThousandFiles = fieldOf(scale, amountKey);
  if (typeof perThousandFiles !== 'number' || perThousandFiles <= 0) {
    return undefined;
  }
  const isExcluded = fieldOf(scale, 'isExcluded');
  return {
    perThousandFiles,
    isExcluded: isPathTest(isExcluded) ? isExcluded : undefined,
    extensions: textsOf(fieldOf(scale, 'extensions')),
    roots: countedRootsOf(fieldOf(scale, 'roots')),
  };
}

export function deadlineScaleOf(analyzer: unknown): SizeScale | undefined {
  return sizeScaleOf(analyzer, 'timeoutScale', 'perThousandFilesMs');
}

function moduleScaleOf(analyzer: unknown): ModuleScale | undefined {
  const scale = fieldOf(analyzer, 'timeoutScale');
  const perModuleMs = fieldOf(scale, 'perModuleMs');
  const moduleFiles = textsOf(fieldOf(scale, 'moduleFiles'));
  return typeof perModuleMs === 'number' && perModuleMs > 0 && moduleFiles.length > 0
    ? { perModuleMs, moduleFiles }
    : undefined;
}

export function moduleAllowanceMs(
  analyzer: unknown,
  liveProjectRoot: string,
  countModules: FileCounter = projectModuleCount,
): number {
  const scale = moduleScaleOf(analyzer);
  return scale === undefined
    ? 0
    : countModules(liveProjectRoot, scale.moduleFiles) * scale.perModuleMs;
}

type ProgramCheck = (liveProjectRoot: string) => boolean;

function megabytesOf(scale: unknown, key: string): number {
  const value = fieldOf(scale, key);
  return typeof value === 'number' && value > 0 ? value : 0;
}

function isProgramCheck(value: unknown): value is ProgramCheck {
  return typeof value === 'function';
}

function programMegabytes(scale: unknown, liveProjectRoot: string): number {
  const holds = fieldOf(scale, 'holdsProgram');
  return isProgramCheck(holds) && holds(liveProjectRoot)
    ? megabytesOf(scale, 'programMegabytes')
    : 0;
}

type ProjectScale = (liveProjectRoot: string) => unknown;

function isProjectScale(value: unknown): value is ProjectScale {
  return typeof value === 'function';
}

function memoryScaleIn(analyzer: unknown, liveProjectRoot: string): unknown {
  const memoryScale = fieldOf(analyzer, 'memoryScale');
  const inProject = fieldOf(memoryScale, 'inProject');
  return isProjectScale(inProject) ? inProject(liveProjectRoot) : memoryScale;
}

export type MemoryEstimate = { readonly total: number; readonly ownProcess: number };

export function memoryEstimate(
  analyzer: unknown,
  liveProjectRoot: string,
  countFiles: FileCounter = projectFileCount,
): MemoryEstimate {
  const memoryScale = memoryScaleIn(analyzer, liveProjectRoot);
  const scale = sizeScaleOf({ memoryScale }, 'memoryScale', 'perThousandFilesMegabytes');
  if (scale === undefined) {
    return { total: 0, ownProcess: 0 };
  }
  const base = megabytesOf(memoryScale, 'baseMegabytes');
  const files = scaledFileCount(scale, liveProjectRoot, countFiles);
  const program = programMegabytes(memoryScale, liveProjectRoot);
  const ownProgram = fieldOf(memoryScale, 'programInChildren') === true ? 0 : program;
  const ownFiles =
    ownProgram > 0 ? files : countFiles(liveProjectRoot, scale.extensions, scale.isExcluded);
  return {
    total: Math.round(base + (files / FILES_PER_STEP) * scale.perThousandFiles + program),
    ownProcess: Math.round(
      base + (ownFiles / FILES_PER_STEP) * scale.perThousandFiles + ownProgram,
    ),
  };
}

export function scaledFileCount(
  scale: SizeScale,
  liveProjectRoot: string,
  countFiles: FileCounter,
): number {
  const roots = scale.roots?.(liveProjectRoot) ?? [liveProjectRoot];
  return roots.reduce(
    (sum, root) =>
      sum +
      countFiles(root, scale.extensions, root === liveProjectRoot ? scale.isExcluded : undefined),
    0,
  );
}

export function scaledDeadlineMs(baseMs: number, scale: SizeScale, fileCount: number): number {
  return baseMs + Math.ceil(fileCount / FILES_PER_STEP) * scale.perThousandFiles;
}

export function memoizedFileCounter(): FileCounter {
  const counted = new Map<PathTest | undefined, Map<string, number>>();
  return (root, extensions, isExcluded) =>
    cachedValue(
      cachedValue(counted, isExcluded, () => new Map<string, number>()),
      JSON.stringify([root, extensions]),
      () => projectFileCount(root, extensions, isExcluded),
    );
}

function gitFileCount(root: string, patterns: readonly string[], isCounted: FileTest): number {
  const listed = spawnSync(
    'git',
    ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', ...patterns],
    { cwd: root, encoding: 'utf8', maxBuffer: GIT_OUTPUT_LIMIT_BYTES, timeout: GIT_TIMEOUT_MS },
  );
  return listed.status === 0
    ? listed.stdout
        .split('\0')
        .filter((file) => file.length > 0 && isCounted(path.basename(file), file)).length
    : 0;
}

type FolderEntries = { readonly entries: Dirent[]; readonly error?: unknown };

function entriesOf(folder: string): FolderEntries {
  try {
    return { entries: readdirSync(folder, { withFileTypes: true }) };
  } catch (error) {
    return { entries: [], error };
  }
}

function isWalkable(entry: Dirent): boolean {
  return entry.isDirectory() && entry.name !== 'node_modules' && !entry.name.startsWith('.');
}

function walkedFileCount(root: string, isCounted: FileTest): number {
  let count = 0;
  const folders = [root];
  for (const folder of folders) {
    const { entries } = entriesOf(folder);
    for (const entry of entries.filter(isWalkable)) {
      folders.push(path.join(folder, entry.name));
    }
    count += entries.filter(
      (entry) =>
        !isWalkable(entry) &&
        entry.isFile() &&
        isCounted(entry.name, posixRelative(root, path.join(folder, entry.name))),
    ).length;
  }
  return count;
}

function countedFiles(root: string, patterns: readonly string[], isCounted: FileTest): number {
  const listed = countListedFiles(root, isCounted) ?? gitFileCount(root, patterns, isCounted);
  return listed > 0 ? listed : walkedFileCount(root, isCounted);
}

export function projectFileCount(
  root: string,
  extensions: readonly string[],
  isExcluded: PathTest = () => false,
): number {
  return countedFiles(
    root,
    extensions.map((extension) => `*.${extension}`),
    (name, relative) =>
      (extensions.length === 0 || extensions.some((extension) => name.endsWith(`.${extension}`))) &&
      !isExcluded(relative),
  );
}

export function projectModuleCount(root: string, moduleFiles: readonly string[]): number {
  return countedFiles(
    root,
    moduleFiles.map((name) => `:(glob)**/${name}`),
    (name) => moduleFiles.includes(name),
  );
}
